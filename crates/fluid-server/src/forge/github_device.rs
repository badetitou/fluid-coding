//! GitHub OAuth device flow. The user approves a short code on GitHub; the server polls GitHub and
//! keeps the resulting token in the forge store, so the browser never sees it. No client secret is
//! needed for the device flow, which is why it suits a local app.

use std::{
    collections::HashMap,
    io::Read,
    sync::Mutex,
    time::{Duration, Instant},
};

use fluid_core::{ForgeAccount, ForgeKind, PluginError};
use reqwest::header::ACCEPT;
use serde::Serialize;
use serde_json::Value;

use super::{ForgeService, forge_error};

pub(crate) const DEFAULT_DEVICE_BASE: &str = "https://github.com";
/// `repo` is needed to read issues of private repositories; public-only use could drop it.
pub(crate) const DEVICE_SCOPE: &str = "repo";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const DEFAULT_INTERVAL: u64 = 5;

/// Where the OAuth app lives. `api_base` is `None` in production (api.github.com); tests point it at
/// a local mock.
#[derive(Debug, Clone)]
pub(crate) struct GitHubOAuth {
    pub(crate) client_id: String,
    pub(crate) device_base: String,
    pub(crate) api_base: Option<String>,
}

#[derive(Debug)]
pub(crate) struct PendingDevice {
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

#[derive(Default)]
pub(crate) struct DeviceFlows {
    pending: Mutex<HashMap<String, PendingDevice>>,
}

fn random_hex(bytes: usize) -> Result<String, PluginError> {
    let mut buffer = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut buffer))
        .map_err(|_| forge_error("could not create a sign-in handle"))?;
    Ok(buffer.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn text(value: &Value, field: &str) -> Option<String> {
    value.get(field)?.as_str().map(str::to_string)
}

impl ForgeService {
    fn github_oauth(&self) -> Result<&GitHubOAuth, PluginError> {
        self.github.as_ref().ok_or_else(|| {
            forge_error("GitHub sign-in is not configured: set FLUID_GITHUB_CLIENT_ID")
        })
    }

    pub(crate) async fn start_github_device(&self) -> Result<DeviceStart, PluginError> {
        let oauth = self.github_oauth()?;
        let response = self
            .client
            .post(format!("{}/login/device/code", oauth.device_base))
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", oauth.client_id.as_str()),
                ("scope", DEVICE_SCOPE),
            ])
            .send()
            .await
            .map_err(|_| forge_error("GitHub sign-in request failed"))?;
        if !response.status().is_success() {
            return Err(forge_error("GitHub refused the sign-in request"));
        }
        let value: Value = response
            .json()
            .await
            .map_err(|_| forge_error("invalid GitHub sign-in response"))?;
        let device_code = text(&value, "device_code")
            .ok_or_else(|| forge_error("invalid GitHub sign-in response"))?;
        let user_code = text(&value, "user_code")
            .ok_or_else(|| forge_error("invalid GitHub sign-in response"))?;
        let verification_uri = text(&value, "verification_uri")
            .unwrap_or_else(|| format!("{}/login/device", oauth.device_base));
        let expires_in = value
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(900);
        let interval = value
            .get("interval")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_INTERVAL);
        let id = random_hex(16)?;
        self.devices
            .pending
            .lock()
            .map_err(|_| forge_error("sign-in state is unavailable"))?
            .insert(
                id.clone(),
                PendingDevice {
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

    pub(crate) async fn poll_github_device(&self, id: &str) -> Result<DevicePoll, PluginError> {
        let oauth = self.github_oauth()?.clone();
        let (device_code, interval, expired) = {
            let pending = self
                .devices
                .pending
                .lock()
                .map_err(|_| forge_error("sign-in state is unavailable"))?;
            match pending.get(id) {
                None => return Err(forge_error("unknown sign-in handle")),
                Some(entry) => (
                    entry.device_code.clone(),
                    entry.interval,
                    Instant::now() >= entry.expires_at,
                ),
            }
        };
        if expired {
            self.forget_device(id)?;
            return Ok(DevicePoll {
                status: "expired",
                interval: None,
                account: None,
            });
        }
        let response = self
            .client
            .post(format!("{}/login/oauth/access_token", oauth.device_base))
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", oauth.client_id.as_str()),
                ("device_code", device_code.as_str()),
                ("grant_type", DEVICE_GRANT),
            ])
            .send()
            .await
            .map_err(|_| forge_error("GitHub sign-in request failed"))?;
        let value: Value = response
            .json()
            .await
            .map_err(|_| forge_error("invalid GitHub sign-in response"))?;

        if let Some(token) = text(&value, "access_token") {
            let account = self.store_github_account(&oauth, &token).await?;
            self.forget_device(id)?;
            return Ok(DevicePoll {
                status: "done",
                interval: None,
                account: Some(account),
            });
        }
        match text(&value, "error").as_deref() {
            Some("authorization_pending") => Ok(DevicePoll {
                status: "pending",
                interval: Some(interval),
                account: None,
            }),
            Some("slow_down") => {
                let next = value
                    .get("interval")
                    .and_then(Value::as_u64)
                    .unwrap_or(interval + DEFAULT_INTERVAL);
                self.set_interval(id, next)?;
                Ok(DevicePoll {
                    status: "pending",
                    interval: Some(next),
                    account: None,
                })
            }
            Some("access_denied") => {
                self.forget_device(id)?;
                Ok(DevicePoll {
                    status: "denied",
                    interval: None,
                    account: None,
                })
            }
            Some("expired_token") => {
                self.forget_device(id)?;
                Ok(DevicePoll {
                    status: "expired",
                    interval: None,
                    account: None,
                })
            }
            _ => Err(forge_error("GitHub sign-in failed")),
        }
    }

    fn forget_device(&self, id: &str) -> Result<(), PluginError> {
        self.devices
            .pending
            .lock()
            .map_err(|_| forge_error("sign-in state is unavailable"))?
            .remove(id);
        Ok(())
    }

    fn set_interval(&self, id: &str, interval: u64) -> Result<(), PluginError> {
        if let Some(entry) = self
            .devices
            .pending
            .lock()
            .map_err(|_| forge_error("sign-in state is unavailable"))?
            .get_mut(id)
        {
            entry.interval = interval;
        }
        Ok(())
    }

    /// Stores the OAuth token as a GitHub account. A second sign-in as the same user replaces the
    /// token of that account instead of creating a duplicate.
    async fn store_github_account(
        &self,
        oauth: &GitHubOAuth,
        token: &str,
    ) -> Result<ForgeAccount, PluginError> {
        let api = oauth
            .api_base
            .clone()
            .unwrap_or_else(|| "https://api.github.com".into());
        let response = self
            .client
            .get(format!("{api}/user"))
            .bearer_auth(token)
            .header(ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .map_err(|_| forge_error("could not read the GitHub account"))?;
        if !response.status().is_success() {
            return Err(forge_error("could not read the GitHub account"));
        }
        let user: Value = response
            .json()
            .await
            .map_err(|_| forge_error("could not read the GitHub account"))?;
        let login =
            text(&user, "login").ok_or_else(|| forge_error("could not read the GitHub account"))?;

        self.store_oauth_account(
            ForgeKind::GitHub,
            "GitHub",
            oauth.api_base.clone(),
            login,
            vec![DEVICE_SCOPE.into()],
            token,
        )
        .await
    }
}

#[cfg(test)]
#[path = "github_device_tests.rs"]
mod tests;
