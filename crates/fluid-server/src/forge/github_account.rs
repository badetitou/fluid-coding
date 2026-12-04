//! Reads the GitHub user behind a device-flow token. Kept apart from the device handshake so
//! response failures can carry the HTTP status without growing either module.

use fluid_core::{DeviceIdentity, PluginError};
use reqwest::{Client, header::ACCEPT};
use serde_json::Value;

use super::{
    forge_error,
    github_device::{DEVICE_SCOPE, GitHubOAuth},
};

fn field(value: &Value, name: &str) -> Option<String> {
    value.get(name)?.as_str().map(str::to_string)
}

async fn read_error(response: reqwest::Response) -> PluginError {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let message = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|value| field(&value, "message"))
        .unwrap_or(body);
    let message: String = message.chars().take(160).collect();
    let message = if message.trim().is_empty() {
        "no detail".to_string()
    } else {
        message
    };
    forge_error(&format!(
        "GitHub account read failed (HTTP {status}): {message}"
    ))
}

/// Who owns `token`. The kernel stores it as a GitHub account; a second sign-in as the same user
/// replaces the token of that account instead of creating a duplicate.
pub(super) async fn identity(
    client: &Client,
    oauth: &GitHubOAuth,
    token: &str,
) -> Result<DeviceIdentity, PluginError> {
    let api = oauth
        .api_base
        .clone()
        .unwrap_or_else(|| "https://api.github.com".into());
    let response = client
        .get(format!("{api}/user"))
        .bearer_auth(token)
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| forge_error(&format!("could not read the GitHub account: {error}")))?;
    if !response.status().is_success() {
        return Err(read_error(response).await);
    }
    let user: Value = response
        .json()
        .await
        .map_err(|_| forge_error("could not read the GitHub account"))?;
    let login =
        field(&user, "login").ok_or_else(|| forge_error("could not read the GitHub account"))?;
    Ok(DeviceIdentity {
        label: "GitHub".into(),
        base_url: oauth.api_base.clone(),
        username: login,
        scopes: vec![DEVICE_SCOPE.into()],
        token: token.into(),
    })
}
