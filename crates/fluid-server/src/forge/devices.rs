//! Pending device sign-ins, kept by the kernel. A plugin does the HTTP exchanges and answers with
//! typed steps; the kernel holds the device code, the polling interval and expiry, and stores the
//! account once the user approves, so the token never reaches the plugin's caller or the browser.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use fluid_core::{DeviceStep, ForgeAccount, ForgeError, ForgeKind, PluginError};
use serde::Serialize;

use super::{BoundForge, forge_error};

const DEFAULT_INTERVAL: u64 = 5;
/// A device code never lives longer than an hour here, whatever the forge claims.
const MAX_EXPIRES_IN: u64 = 3600;
/// Concurrent sign-ins the kernel keeps; one user needs one, so this is generous.
const MAX_PENDING: usize = 32;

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

    /// Drops flows nobody finished. `keep` is the flow being polled, so its expiry is still reported.
    fn prune(&self, keep: Option<&str>) -> Result<(), PluginError> {
        let now = Instant::now();
        self.lock()?
            .retain(|id, entry| entry.expires_at > now || Some(id.as_str()) == keep);
        Ok(())
    }

    /// Adds a flow after pruning; a full map refuses with a typed error instead of growing.
    fn insert(&self, id: String, pending: Pending) -> Result<(), PluginError> {
        self.prune(None)?;
        let mut flows = self.lock()?;
        if flows.len() >= MAX_PENDING {
            return Err(forge_error(
                "too many sign-ins in progress; finish or wait for one to expire",
            ));
        }
        flows.insert(id, pending);
        Ok(())
    }
}

fn random_hex(bytes: usize) -> Result<String, PluginError> {
    let mut buffer = vec![0u8; bytes];
    aws_lc_rs::rand::fill(&mut buffer).map_err(|_| {
        tracing::error!("the system random generator failed while creating a sign-in handle");
        forge_error("could not create a sign-in handle")
    })?;
    Ok(buffer.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl BoundForge<'_> {
    /// Starts a sign-in with this plugin. The response carries the code the user types on the forge.
    pub(crate) async fn device_start(&self) -> Result<DeviceStart, ForgeError> {
        let grant = self.plugin.device_start().await?;
        let id = random_hex(16)?;
        // The lifetime comes from the forge: cap it so a huge value cannot overflow the clock.
        let expires_in = grant.expires_in.min(MAX_EXPIRES_IN);
        let expires_at = Instant::now()
            .checked_add(Duration::from_secs(expires_in))
            .ok_or_else(|| forge_error("invalid sign-in lifetime"))?;
        self.service.devices.insert(
            id.clone(),
            Pending {
                kind: self.kind(),
                device_code: grant.device_code,
                interval: grant.interval,
                expires_at,
            },
        )?;
        Ok(DeviceStart {
            id,
            user_code: grant.user_code,
            verification_uri: grant.verification_uri,
            expires_in,
            interval: grant.interval,
        })
    }

    /// Polls one sign-in. An approved one is stored as an account; only the account (no token) is
    /// returned.
    pub(crate) async fn device_poll(&self, id: &str) -> Result<DevicePoll, ForgeError> {
        let flows = &self.service.devices;
        flows.prune(Some(id))?;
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fluid_core::{
        DeviceGrant, ForgeFuture, ForgeKind, ForgePort, PluginManifest, Task, forge_manifest,
    };
    use serde_json::Value;

    use super::*;
    use crate::forge::ForgeService;

    /// A plugin whose forge claims an absurd sign-in lifetime.
    struct Forever;

    impl ForgePort for Forever {
        fn manifest(&self) -> PluginManifest {
            forge_manifest(ForgeKind::GitHub)
        }
        fn kind(&self) -> ForgeKind {
            ForgeKind::GitHub
        }
        fn repository_slug(&self, _remote: &str) -> Option<String> {
            None
        }
        fn issue_task(&self, _slug: &str, _issue: &Value) -> Option<Task> {
            None
        }
        fn device_start(&self) -> ForgeFuture<'_, DeviceGrant> {
            Box::pin(async {
                Ok(DeviceGrant {
                    device_code: "dc".into(),
                    user_code: "ABCD".into(),
                    verification_uri: "https://example.test/device".into(),
                    expires_in: u64::MAX,
                    interval: 5,
                })
            })
        }
    }

    #[tokio::test]
    async fn a_huge_forge_lifetime_is_capped_instead_of_overflowing() {
        let home = std::env::temp_dir().join(format!("fluid-device-cap-{}", std::process::id()));
        let service = ForgeService::new(home);
        let forge = BoundForge::new(&service, Arc::new(Forever));
        let start = forge.device_start().await.expect("capped, not a panic");
        assert_eq!(start.expires_in, MAX_EXPIRES_IN);
        let poll = forge.device_poll(&start.id).await;
        assert!(poll.is_err(), "the Forever plugin offers no poll");
    }

    fn pending(expires_at: Instant) -> Pending {
        Pending {
            kind: ForgeKind::GitHub,
            device_code: "dc".into(),
            interval: 5,
            expires_at,
        }
    }

    #[test]
    fn abandoned_flows_are_pruned_and_the_map_is_capped() {
        let flows = DeviceFlows::default();
        flows
            .insert("old".into(), pending(Instant::now()))
            .expect("insert");
        let later = Instant::now() + Duration::from_secs(60);
        flows
            .insert("fresh".into(), pending(later))
            .expect("insert");
        let ids: Vec<String> = flows.lock().expect("lock").keys().cloned().collect();
        assert_eq!(ids, vec!["fresh".to_string()], "the expired flow is gone");

        for number in 0..MAX_PENDING - 1 {
            flows
                .insert(format!("flow-{number}"), pending(later))
                .expect("room left");
        }
        let error = flows
            .insert("one-too-many".into(), pending(later))
            .expect_err("full");
        assert!(error.message.contains("too many sign-ins"));
    }

    #[test]
    fn a_polled_flow_survives_pruning_to_report_its_expiry() {
        let flows = DeviceFlows::default();
        flows
            .insert("polled".into(), pending(Instant::now()))
            .expect("insert");
        flows.prune(Some("polled")).expect("prune");
        assert_eq!(flows.lock().expect("lock").len(), 1);
    }

    #[test]
    fn handles_are_random_hex() {
        let first = random_hex(16).expect("handle");
        assert_eq!(first.len(), 32);
        assert_ne!(first, random_hex(16).expect("handle"));
    }
}
