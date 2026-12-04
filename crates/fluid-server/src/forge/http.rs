//! Shared HTTP helpers for the GitHub and GitLab adapters. Every remote error is converted to a
//! fixed message: URLs, headers and tokens never reach a response body or a log line.

use std::time::Duration;

use fluid_core::{ForgeCredentials, ForgeKind, PluginError};
use reqwest::{Client, Method, StatusCode};
use serde_json::Value;

use super::{failure::write_failure, forge_error};

pub(super) struct ForgeHttp<'a> {
    client: &'a Client,
    credentials: &'a ForgeCredentials,
    root: String,
}

impl<'a> ForgeHttp<'a> {
    pub(super) fn new(client: &'a Client, credentials: &'a ForgeCredentials) -> Self {
        let (default, suffix) = match credentials.kind {
            ForgeKind::GitHub => ("https://api.github.com", "/api/v3"),
            ForgeKind::GitLab => ("https://gitlab.com/api/v4", "/api/v4"),
        };
        // Cloud defaults are already API roots: GitHub's `https://api.github.com` must not get the
        // GitHub Enterprise `/api/v3` suffix, or every cloud request returns 404. An explicit base
        // URL names a forge instance, so it gets the standard REST suffix unless it already is an
        // API root (e.g. `http://localhost:8080/api/v4`).
        let root = match credentials.base_url.as_deref() {
            None => default.to_string(),
            Some(configured) => {
                let configured = configured.trim_end_matches('/');
                if configured.contains("/api/v3") || configured.contains("/api/v4") {
                    configured.to_string()
                } else {
                    format!("{configured}{suffix}")
                }
            }
        };
        Self {
            client,
            credentials,
            root,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.root)
    }

    /// `None` means the endpoint reported 404: adapters degrade optional data instead of failing.
    pub(super) async fn get(&self, path: &str) -> Result<Option<Value>, PluginError> {
        let response = self
            .client
            .get(self.url(path))
            .bearer_auth(&self.credentials.token)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|_| forge_error("forge request failed"))?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(forge_error("forge request failed"));
        }
        response
            .json::<Value>()
            .await
            .map(Some)
            .map_err(|_| forge_error("invalid forge response"))
    }

    /// A JSON array a repository must answer: a 404 is an error here, not an empty list.
    pub(super) async fn get_array(&self, path: &str) -> Result<Vec<Value>, PluginError> {
        let value = self
            .get(path)
            .await?
            .ok_or_else(|| forge_error("forge repository not found or not accessible"))?;
        value
            .as_array()
            .cloned()
            .ok_or_else(|| forge_error("invalid forge issues response"))
    }

    /// Writes reach the same token-bearing service as reads; no token or URL enters an error.
    pub(super) async fn post(&self, path: &str, payload: &Value) -> Result<Value, PluginError> {
        self.write(Method::POST, path, payload).await
    }

    /// Like `post`, but a refusal carries the forge's own message so the user sees why.
    pub(super) async fn post_reporting(
        &self,
        path: &str,
        payload: &Value,
    ) -> Result<Value, PluginError> {
        let response = self
            .client
            .post(self.url(path))
            .bearer_auth(&self.credentials.token)
            .timeout(Duration::from_secs(20))
            .json(payload)
            .send()
            .await
            .map_err(|_| forge_error("forge request failed"))?;
        let status = response.status();
        let body = response.json::<Value>().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(write_failure(status.as_u16(), &body));
        }
        Ok(body)
    }

    /// GitHub updates an issue with PATCH, GitLab with PUT.
    pub(super) async fn update(
        &self,
        method: Method,
        path: &str,
        payload: &Value,
    ) -> Result<Value, PluginError> {
        self.write(method, path, payload).await
    }

    async fn write(
        &self,
        method: Method,
        path: &str,
        payload: &Value,
    ) -> Result<Value, PluginError> {
        let response = self
            .client
            .request(method, self.url(path))
            .bearer_auth(&self.credentials.token)
            .timeout(Duration::from_secs(20))
            .json(payload)
            .send()
            .await
            .map_err(|_| forge_error("forge request failed"))?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(forge_error(
                "forge refused the write; check account permissions",
            ));
        }
        if !status.is_success() {
            return Err(forge_error("forge request failed"));
        }
        response
            .json::<Value>()
            .await
            .map_err(|_| forge_error("invalid forge response"))
    }
}

/// GitLab needs a project path encoded as one segment: `group/proj` becomes `group%2Fproj`.
pub(super) fn encode_path(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{byte:02X}"));
            }
        }
    }
    encoded
}

/// Parse `github:owner/repo#8` / `gitlab:group/proj!12` back to the API project and number.
pub(crate) fn parse_review_id(kind: ForgeKind, id: &str) -> Result<(String, u64), PluginError> {
    let (prefix, separator) = match kind {
        ForgeKind::GitHub => ("github:", '#'),
        ForgeKind::GitLab => ("gitlab:", '!'),
    };
    let rest = id
        .strip_prefix(prefix)
        .ok_or_else(|| forge_error("invalid review id"))?;
    let (project, number) = rest
        .rsplit_once(separator)
        .ok_or_else(|| forge_error("invalid review id"))?;
    if !valid_project(project) {
        return Err(forge_error("invalid review id"));
    }
    let number = number
        .parse::<u64>()
        .map_err(|_| forge_error("invalid review id"))?;
    if number == 0 {
        return Err(forge_error("invalid review id"));
    }
    Ok((project.to_string(), number))
}

pub(super) fn valid_project(project: &str) -> bool {
    !project.is_empty()
        && project.len() <= 200
        && project.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        })
}

pub(super) fn str_field(value: &Value, pointer: &str) -> String {
    pointer
        .split('.')
        .try_fold(value, |current, key| current.get(key))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub(super) fn u64_field(value: &Value, pointer: &str) -> u64 {
    pointer
        .split('.')
        .try_fold(value, |current, key| current.get(key))
        .and_then(Value::as_u64)
        .unwrap_or_default()
}

pub(super) fn array_field<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    let field = if key.is_empty() {
        Some(value)
    } else {
        value.get(key)
    };
    field
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(kind: ForgeKind, base_url: Option<&str>) -> ForgeCredentials {
        ForgeCredentials {
            account_id: "acct-test".into(),
            kind,
            base_url: base_url.map(str::to_string),
            token: "not-a-real-token".into(),
        }
    }

    fn root(kind: ForgeKind, base_url: Option<&str>) -> String {
        let account = account(kind, base_url);
        ForgeHttp::new(&Client::new(), &account).root
    }

    #[test]
    fn github_cloud_uses_the_api_root_without_an_enterprise_suffix() {
        let root = root(ForgeKind::GitHub, None);
        assert_eq!(root, "https://api.github.com");
        assert!(!root.contains("/api/v3"));
    }

    #[test]
    fn gitlab_cloud_keeps_its_api_suffix() {
        assert_eq!(root(ForgeKind::GitLab, None), "https://gitlab.com/api/v4");
    }

    #[test]
    fn a_forge_instance_gets_the_rest_suffix() {
        assert_eq!(
            root(ForgeKind::GitHub, Some("https://ghe.example.com/")),
            "https://ghe.example.com/api/v3"
        );
        assert_eq!(
            root(ForgeKind::GitLab, Some("https://gitlab.example.com")),
            "https://gitlab.example.com/api/v4"
        );
    }

    #[test]
    fn an_explicit_api_root_is_used_verbatim() {
        assert_eq!(
            root(ForgeKind::GitHub, Some("https://ghe.example.com/api/v3")),
            "https://ghe.example.com/api/v3"
        );
    }
}
