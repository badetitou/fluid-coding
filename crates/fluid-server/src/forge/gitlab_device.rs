//! GitLab OAuth device flow (GitLab 17.9+). Tokens stay in the server-side forge store.

use super::{
    ForgeService, forge_error,
    github_device::{DevicePoll, DeviceStart},
};
use fluid_core::{ForgeAccount, ForgeKind, PluginError};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::Read,
    sync::Mutex,
    time::{Duration, Instant},
};

const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// `api` covers both issue snapshots and issue creation; `read_api` cannot write issues.
const SCOPE: &str = "api";
const DEFAULT_INTERVAL: u64 = 5;

#[derive(Debug, Clone)]
pub(crate) struct GitLabOAuth {
    pub(crate) client_id: String,
    pub(crate) instance_base: String,
    pub(crate) api_base: String,
}
#[derive(Debug)]
struct Pending {
    device_code: String,
    interval: u64,
    expires_at: Instant,
}
#[derive(Default)]
pub(crate) struct GitLabDeviceFlows {
    pending: Mutex<HashMap<String, Pending>>,
}

fn text(value: &Value, field: &str) -> Option<String> {
    value.get(field)?.as_str().map(str::to_string)
}
fn random_id() -> Result<String, PluginError> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|_| forge_error("could not create a sign-in handle"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl ForgeService {
    fn gitlab_oauth(&self) -> Result<&GitLabOAuth, PluginError> {
        self.gitlab
            .as_ref()
            .ok_or_else(|| forge_error("GitLab sign-in is not configured for this build"))
    }

    pub(crate) async fn start_gitlab_device(&self) -> Result<DeviceStart, PluginError> {
        let oauth = self.gitlab_oauth()?;
        let response = self
            .client
            .post(format!("{}/oauth/authorize_device", oauth.instance_base))
            .form(&[("client_id", oauth.client_id.as_str()), ("scope", SCOPE)])
            .send()
            .await
            .map_err(|_| forge_error("GitLab sign-in request failed"))?;
        if !response.status().is_success() {
            // A 400 here usually means the registered application does not allow the device grant
            // or the requested scope. Surface that hint instead of a bare "refused" message.
            let detail = response
                .json::<Value>()
                .await
                .ok()
                .and_then(|value| text(&value, "error_description"))
                .unwrap_or_else(|| "unknown reason".into());
            let detail: String = detail.chars().take(160).collect();
            return Err(forge_error(&format!(
                "GitLab refused the sign-in request: {detail}. Check that the application allows the Device grant and the api scope"
            )));
        }
        let value: Value = response
            .json()
            .await
            .map_err(|_| forge_error("invalid GitLab sign-in response"))?;
        let device_code = text(&value, "device_code")
            .ok_or_else(|| forge_error("invalid GitLab sign-in response"))?;
        let user_code = text(&value, "user_code")
            .ok_or_else(|| forge_error("invalid GitLab sign-in response"))?;
        let verification_uri = text(&value, "verification_uri_complete")
            .or_else(|| text(&value, "verification_uri"))
            .ok_or_else(|| forge_error("invalid GitLab sign-in response"))?;
        let expires_in = value
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(300);
        let interval = value
            .get("interval")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_INTERVAL);
        let id = random_id()?;
        self.gitlab_devices
            .pending
            .lock()
            .map_err(|_| forge_error("sign-in state is unavailable"))?
            .insert(
                id.clone(),
                Pending {
                    device_code,
                    interval,
                    expires_at: Instant::now() + Duration::from_secs(expires_in),
                },
            );
        Ok(DeviceStart {
            id,
            user_code,
            verification_uri,
            expires_in,
            interval,
        })
    }

    pub(crate) async fn poll_gitlab_device(&self, id: &str) -> Result<DevicePoll, PluginError> {
        let oauth = self.gitlab_oauth()?.clone();
        let (device_code, interval, expired) = {
            let pending = self
                .gitlab_devices
                .pending
                .lock()
                .map_err(|_| forge_error("sign-in state is unavailable"))?;
            let entry = pending
                .get(id)
                .ok_or_else(|| forge_error("unknown sign-in handle"))?;
            (
                entry.device_code.clone(),
                entry.interval,
                Instant::now() >= entry.expires_at,
            )
        };
        if expired {
            return self.finish_gitlab(id, "expired", None);
        }
        let response = self
            .client
            .post(format!("{}/oauth/token", oauth.instance_base))
            .form(&[
                ("client_id", oauth.client_id.as_str()),
                ("device_code", device_code.as_str()),
                ("grant_type", DEVICE_GRANT),
            ])
            .send()
            .await
            .map_err(|_| forge_error("GitLab sign-in request failed"))?;
        let value: Value = response
            .json()
            .await
            .map_err(|_| forge_error("invalid GitLab sign-in response"))?;
        if let Some(token) = text(&value, "access_token") {
            let account = self.store_gitlab_account(&oauth, &token).await?;
            return self.finish_gitlab(id, "done", Some(account));
        }
        match text(&value, "error").as_deref() {
            Some("authorization_pending") => Ok(DevicePoll {
                status: "pending",
                interval: Some(interval),
                account: None,
            }),
            Some("slow_down") => {
                let next = interval + DEFAULT_INTERVAL;
                if let Some(entry) = self
                    .gitlab_devices
                    .pending
                    .lock()
                    .map_err(|_| forge_error("sign-in state is unavailable"))?
                    .get_mut(id)
                {
                    entry.interval = next;
                }
                Ok(DevicePoll {
                    status: "pending",
                    interval: Some(next),
                    account: None,
                })
            }
            Some("access_denied") => self.finish_gitlab(id, "denied", None),
            Some("expired_token") => self.finish_gitlab(id, "expired", None),
            _ => Err(forge_error("GitLab sign-in failed")),
        }
    }

    fn finish_gitlab(
        &self,
        id: &str,
        status: &'static str,
        account: Option<ForgeAccount>,
    ) -> Result<DevicePoll, PluginError> {
        self.gitlab_devices
            .pending
            .lock()
            .map_err(|_| forge_error("sign-in state is unavailable"))?
            .remove(id);
        Ok(DevicePoll {
            status,
            interval: None,
            account,
        })
    }

    async fn store_gitlab_account(
        &self,
        oauth: &GitLabOAuth,
        token: &str,
    ) -> Result<ForgeAccount, PluginError> {
        let response = self
            .client
            .get(format!("{}/user", oauth.api_base))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| forge_error("could not read the GitLab account"))?;
        if !response.status().is_success() {
            return Err(forge_error("could not read the GitLab account"));
        }
        let user: Value = response
            .json()
            .await
            .map_err(|_| forge_error("could not read the GitLab account"))?;
        let username = text(&user, "username")
            .ok_or_else(|| forge_error("could not read the GitLab account"))?;
        self.store_oauth_account(
            ForgeKind::GitLab,
            "GitLab",
            Some(oauth.api_base.clone()),
            username,
            vec![SCOPE.into()],
            token,
        )
        .await
    }
}

#[cfg(test)]
#[path = "gitlab_device_tests.rs"]
mod tests;
