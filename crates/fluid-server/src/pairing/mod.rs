//! Pairing another device on the local network (ADR-0049). The service owns the opt-in HTTPS
//! listener and the registry of one-time tokens and device sessions.

mod guard;
mod lan_ip;
mod qr;
mod registry;
mod routes;
mod tls;

#[cfg(test)]
mod lan_tests;

use std::{
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard},
};

use axum::Router;
use axum_server::{Handle, tls_rustls::RustlsConfig};
use serde::Serialize;
use tracing::{info, warn};

use crate::{AppState, error::ApiError, time};
use registry::{RedeemError, Registry};

pub(crate) use guard::require_device;
pub(crate) use routes::{lan_routes, manage_routes};

struct Running {
    handle: Handle<SocketAddr>,
    address: SocketAddr,
    fingerprint: String,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Default)]
pub(crate) struct PairingService {
    registry: Arc<Mutex<Registry>>,
    running: tokio::sync::Mutex<Option<Running>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Offer {
    url: String,
    qr_svg: String,
    address: String,
    expires_at: String,
    fingerprint: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeviceView {
    id: String,
    label: String,
    paired_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    active: bool,
    address: Option<String>,
    devices: Vec<DeviceView>,
}

fn lock(registry: &Mutex<Registry>) -> MutexGuard<'_, Registry> {
    // A poisoned lock only means another request panicked mid-update; the data is still valid.
    registry
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl PairingService {
    #[cfg(test)]
    pub(crate) fn issue_for_test(&self) -> String {
        lock(&self.registry)
            .issue(time::now_unix())
            .expect("issue")
            .0
    }

    pub(crate) fn authenticate(&self, secret: &str) -> bool {
        lock(&self.registry).authenticate(secret, time::now_unix())
    }

    pub(crate) fn redeem(&self, token: &str, label: &str) -> Result<String, ApiError> {
        match lock(&self.registry).redeem(token, label, time::now_unix()) {
            Ok((_, secret)) => Ok(secret),
            Err(RedeemError::Invalid) => Err(ApiError::unauthorized("pairing code not valid")),
            Err(RedeemError::Expired) => {
                Err(ApiError::gone("pairing code expired; ask for a new one"))
            }
            Err(RedeemError::TooManyDevices) => Err(ApiError::conflict("too many paired devices")),
        }
    }

    pub(crate) async fn status(&self) -> Status {
        let running = self.running.lock().await;
        let devices = lock(&self.registry)
            .devices(time::now_unix())
            .into_iter()
            .map(|device| DeviceView {
                id: device.id,
                label: device.label,
                paired_at: time::iso_at(device.paired_at),
            })
            .collect();
        Status {
            active: running.is_some(),
            address: running.as_ref().map(|r| r.address.to_string()),
            devices,
        }
    }

    pub(crate) async fn revoke(&self, id: &str) -> Result<Status, ApiError> {
        if !lock(&self.registry).revoke(id) {
            return Err(ApiError::not_found("no such paired device"));
        }
        Ok(self.status().await)
    }

    /// Closes the listener and signs every device out. The listener guard is held throughout, so a
    /// concurrent `start` cannot hand out an offer that this call then wipes.
    pub(crate) async fn stop(&self) -> Status {
        let mut running = self.running.lock().await;
        if let Some(live) = running.take() {
            live.handle
                .graceful_shutdown(Some(std::time::Duration::from_secs(2)));
            info!(address = %live.address, "pairing listener stopped");
        }
        lock(&self.registry).clear();
        drop(running);
        self.status().await
    }

    /// Starts the listener when needed and opens a fresh one-time offer.
    pub(crate) async fn start(&self, state: &AppState) -> Result<Offer, ApiError> {
        let mut running = self.running.lock().await;
        // A serve task that died leaves a stale handle behind: start over rather than reuse it.
        if running.as_ref().is_some_and(|live| live.task.is_finished()) {
            running.take();
        }
        if running.is_none() {
            *running = Some(self.listen(state).await?);
        }
        let live = running
            .as_ref()
            .ok_or_else(|| ApiError::internal("pairing listener missing"))?;
        let now = time::now_unix();
        let (token, expires_at) = lock(&self.registry)
            .issue(now)
            .map_err(|_| ApiError::internal("system random source failed"))?;
        let url = format!("https://{}/pair#{token}", live.address);
        let qr_svg = qr::svg_for(&url).map_err(|error| ApiError::internal(error.to_string()))?;
        Ok(Offer {
            url,
            qr_svg,
            address: live.address.to_string(),
            expires_at: time::iso_at(expires_at),
            fingerprint: live.fingerprint.clone(),
        })
    }

    async fn listen(&self, state: &AppState) -> Result<Running, ApiError> {
        let ip = lan_ip::detect().ok_or_else(|| {
            ApiError::unavailable("no private local network address found; connect to Wi-Fi first")
        })?;
        let listener = TcpListener::bind((ip, 0))
            .and_then(|l| l.set_nonblocking(true).map(|()| l))
            .map_err(|error| {
                ApiError::internal(format!("cannot open the pairing port: {error}"))
            })?;
        let address = listener
            .local_addr()
            .map_err(|error| ApiError::internal(error.to_string()))?;
        let identity =
            tls::self_signed(ip).map_err(|error| ApiError::internal(error.to_string()))?;
        let config = RustlsConfig::from_pem(
            identity.cert_pem.into_bytes(),
            identity.key_pem.into_bytes(),
        )
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
        let app: Router = crate::lan_app(state.clone(), &format!("https://{address}"));
        let handle = Handle::new();
        let server = axum_server::from_tcp_rustls(listener, config)
            .map_err(|error| ApiError::internal(error.to_string()))?
            .handle(handle.clone());
        let task = tokio::spawn(async move {
            if let Err(error) = server.serve(app.into_make_service()).await {
                warn!(%error, "pairing listener ended with an error");
            }
        });
        info!(%address, "pairing listener started");
        Ok(Running {
            handle,
            address,
            fingerprint: identity.fingerprint,
            task,
        })
    }
}
