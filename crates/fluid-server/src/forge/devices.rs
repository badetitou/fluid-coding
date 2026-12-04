//! Pending device sign-ins, kept by the kernel. A plugin does the HTTP exchanges and answers with
//! typed steps; the kernel holds the device code, the polling interval and expiry, and stores the
//! account once the user approves, so the token never reaches the plugin's caller or the browser.

use std::{
    collections::HashMap,
    io::Read,
    sync::Mutex,
    time::{Duration, Instant},
};

use fluid_core::{DeviceStep, ForgeAccount, ForgeError, ForgeKind, PluginError};
use serde::Serialize;

use super::{BoundForge, forge_error};

const DEFAULT_INTERVAL: u64 = 5;

#[derive(Debug)]
struct Pending {
    kind: ForgeKind,
    device_code: String,
    interval: u64,
    expires_at: Instant,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeviceStart {
    pub(crate) id: String,
    pub(crate) user_code: String,
    pub(crate) verification_uri: String,
    pub(crate) expires_in: u64,
    pub(crate) interval: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DevicePoll {
    /// `pending`, `done`, `denied` or `expired`.
    pub(crate) status: &'static str,
    pub(crate) interval: Option<u64>,
    pub(crate) account: Option<ForgeAccount>,
}

impl DevicePoll {
    fn ended(status: &'static str) -> Self {
        Self {
            status,
            interval: None,
            account: None,
        }
    }

    fn pending(interval: u64) -> Self {
        Self {
            status: "pending",
            interval: Some(interval),
            account: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct DeviceFlows {
    pending: Mutex<HashMap<String, Pending>>,
}

impl DeviceFlows {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, Pending>>, PluginError> {
        self.pending
            .lock()
            .map_err(|_| forge_error("sign-in state is unavailable"))
    }

    fn forget(&self, id: &str) -> Result<(), PluginError> {
        self.lock()?.remove(id);
        Ok(())
    }
}

fn random_hex(bytes: usize) -> Result<String, PluginError> {
    let mut buffer = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut buffer))
        .map_err(|_| forge_error("could not create a sign-in handle"))?;
    Ok(buffer.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl BoundForge<'_> {
    /// Starts a sign-in with this plugin. The response carries the code the user types on the forge.
    pub(crate) async fn device_start(&self) -> Result<DeviceStart, ForgeError> {
        let grant = self.plugin.device_start().await?;
        let id = random_hex(16)?;
        self.service.devices.lock()?.insert(
            id.clone(),
            Pending {
                kind: self.kind(),
                device_code: grant.device_code,
                interval: grant.interval,
                expires_at: Instant::now() + Duration::from_secs(grant.expires_in),
            },
        );
        Ok(DeviceStart {
            id,
            user_code: grant.user_code,
            verification_uri: grant.verification_uri,
            expires_in: grant.expires_in,
            interval: grant.interval,
        })
    }

    /// Polls one sign-in. An approved one is stored as an account; only the account (no token) is
    /// returned.
    pub(crate) async fn device_poll(&self, id: &str) -> Result<DevicePoll, ForgeError> {
        let flows = &self.service.devices;
        let (device_code, interval, expired) = {
            let pending = flows.lock()?;
            match pending.get(id).filter(|entry| entry.kind == self.kind()) {
                None => return Err(forge_error("unknown sign-in handle").into()),
                Some(entry) => (
                    entry.device_code.clone(),
                    entry.interval,
                    Instant::now() >= entry.expires_at,
                ),
            }
        };
        if expired {
            flows.forget(id)?;
            return Ok(DevicePoll::ended("expired"));
        }
        match self.plugin.device_poll(&device_code).await? {
            DeviceStep::Authorized(identity) => {
                let account = self
                    .service
                    .store_oauth_account(
                        self.kind(),
                        &identity.label,
                        identity.base_url,
                        identity.username,
                        identity.scopes,
                        &identity.token,
                    )
                    .await?;
                flows.forget(id)?;
                Ok(DevicePoll {
                    status: "done",
                    interval: None,
                    account: Some(account),
                })
            }
            DeviceStep::Pending => Ok(DevicePoll::pending(interval)),
            DeviceStep::SlowDown(next) => {
                let next = next.unwrap_or(interval + DEFAULT_INTERVAL);
                if let Some(entry) = flows.lock()?.get_mut(id) {
                    entry.interval = next;
                }
                Ok(DevicePoll::pending(next))
            }
            DeviceStep::Denied => {
                flows.forget(id)?;
                Ok(DevicePoll::ended("denied"))
            }
            DeviceStep::Expired => {
                flows.forget(id)?;
                Ok(DevicePoll::ended("expired"))
            }
        }
    }
}
