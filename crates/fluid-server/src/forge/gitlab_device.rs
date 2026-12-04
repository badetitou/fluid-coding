//! GitLab OAuth device flow (GitLab 17.9+), plugin side: the HTTP exchanges only. The kernel keeps
//! the pending flow and the token in the server-side forge store.

use fluid_core::{DeviceGrant, DeviceIdentity, DeviceStep, PluginError};
use reqwest::Client;
use serde_json::Value;

use super::forge_error;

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

fn text(value: &Value, field: &str) -> Option<String> {
    value.get(field)?.as_str().map(str::to_string)
}

pub(super) async fn start(
    client: &Client,
    oauth: &GitLabOAuth,
) -> Result<DeviceGrant, PluginError> {
    let response = client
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
    let invalid = || forge_error("invalid GitLab sign-in response");
    Ok(DeviceGrant {
        device_code: text(&value, "device_code").ok_or_else(invalid)?,
        user_code: text(&value, "user_code").ok_or_else(invalid)?,
        verification_uri: text(&value, "verification_uri_complete")
            .or_else(|| text(&value, "verification_uri"))
            .ok_or_else(invalid)?,
        expires_in: value
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(300),
        interval: value
            .get("interval")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_INTERVAL),
    })
}

pub(super) async fn poll(
    client: &Client,
    oauth: &GitLabOAuth,
    device_code: &str,
) -> Result<DeviceStep, PluginError> {
    let response = client
        .post(format!("{}/oauth/token", oauth.instance_base))
        .form(&[
            ("client_id", oauth.client_id.as_str()),
            ("device_code", device_code),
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
        return identity(client, oauth, &token)
            .await
            .map(DeviceStep::Authorized);
    }
    match text(&value, "error").as_deref() {
        Some("authorization_pending") => Ok(DeviceStep::Pending),
        Some("slow_down") => Ok(DeviceStep::SlowDown(None)),
        Some("access_denied") => Ok(DeviceStep::Denied),
        Some("expired_token") => Ok(DeviceStep::Expired),
        _ => Err(forge_error("GitLab sign-in failed")),
    }
}

async fn identity(
    client: &Client,
    oauth: &GitLabOAuth,
    token: &str,
) -> Result<DeviceIdentity, PluginError> {
    let unreadable = || forge_error("could not read the GitLab account");
    let response = client
        .get(format!("{}/user", oauth.api_base))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| unreadable())?;
    if !response.status().is_success() {
        return Err(unreadable());
    }
    let user: Value = response.json().await.map_err(|_| unreadable())?;
    let username = text(&user, "username").ok_or_else(unreadable)?;
    Ok(DeviceIdentity {
        label: "GitLab".into(),
        base_url: Some(oauth.api_base.clone()),
        username,
        scopes: vec![SCOPE.into()],
        token: token.into(),
    })
}

#[cfg(test)]
#[path = "gitlab_device_tests.rs"]
mod tests;
