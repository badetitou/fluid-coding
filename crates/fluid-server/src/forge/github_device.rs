//! GitHub OAuth device flow, plugin side: the HTTP exchanges only. The user approves a short code
//! on GitHub; the kernel keeps the pending flow and the resulting token in the forge store, so the
//! browser never sees it. No client secret is needed, which is why it suits a local app.

use fluid_core::{DeviceGrant, DeviceStep, PluginError};
use reqwest::{Client, header::ACCEPT};
use serde_json::Value;

use super::forge_error;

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

fn text(value: &Value, field: &str) -> Option<String> {
    value.get(field)?.as_str().map(str::to_string)
}

pub(super) async fn start(
    client: &Client,
    oauth: &GitHubOAuth,
) -> Result<DeviceGrant, PluginError> {
    let response = client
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
    let user_code =
        text(&value, "user_code").ok_or_else(|| forge_error("invalid GitHub sign-in response"))?;
    let verification_uri = text(&value, "verification_uri")
        .unwrap_or_else(|| format!("{}/login/device", oauth.device_base));
    Ok(DeviceGrant {
        device_code,
        user_code,
        verification_uri,
        expires_in: value
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(900),
        interval: value
            .get("interval")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_INTERVAL),
    })
}

pub(super) async fn poll(
    client: &Client,
    oauth: &GitHubOAuth,
    device_code: &str,
) -> Result<DeviceStep, PluginError> {
    let response = client
        .post(format!("{}/login/oauth/access_token", oauth.device_base))
        .header(ACCEPT, "application/json")
        .form(&[
            ("client_id", oauth.client_id.as_str()),
            ("device_code", device_code),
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
        return super::github_account::identity(client, oauth, &token)
            .await
            .map(DeviceStep::Authorized);
    }
    match text(&value, "error").as_deref() {
        Some("authorization_pending") => Ok(DeviceStep::Pending),
        Some("slow_down") => Ok(DeviceStep::SlowDown(
            value.get("interval").and_then(Value::as_u64),
        )),
        Some("access_denied") => Ok(DeviceStep::Denied),
        Some("expired_token") => Ok(DeviceStep::Expired),
        _ => Err(forge_error("GitHub sign-in failed")),
    }
}

#[cfg(test)]
#[path = "github_device_tests.rs"]
mod tests;
