//! Shared HTTP helpers for the GitHub and GitLab adapters. Every remote error is converted to a
//! fixed message: URLs, headers and tokens never reach a response body or a log line.

use std::time::Duration;

use fluid_core::{ForgeKind, PluginError};
use reqwest::{Client, StatusCode};
use serde_json::Value;

use super::{StoredAccount, forge_error};

pub(super) struct ForgeHttp<'a> {
    client: &'a Client,
    account: &'a StoredAccount,
    root: String,
}

impl<'a> ForgeHttp<'a> {
    pub(super) fn new(client: &'a Client, account: &'a StoredAccount) -> Self {
        let default = match account.public.kind {
            ForgeKind::GitHub => "https://api.github.com",
            ForgeKind::GitLab => "https://gitlab.com/api/v4",
        };
        let suffix = match account.public.kind {
            ForgeKind::GitHub => "/api/v3",
            ForgeKind::GitLab => "/api/v4",
        };
        let configured = account
            .public
            .base_url
            .as_deref()
            .unwrap_or(default)
            .trim_end_matches('/');
        // An explicit API root (e.g. `http://localhost:8080/api/v4`) is used verbatim; an instance
        // root gets the standard REST suffix. This covers cloud, self-hosted and local test setups.
        let root = if configured.contains("/api/v3") || configured.contains("/api/v4") {
            configured.to_string()
        } else {
            format!("{configured}{suffix}")
        };
        Self {
            client,
            account,
            root,
        }
    }

    /// `None` means the endpoint reported 404: adapters degrade optional data instead of failing.
    pub(super) async fn get(&self, path: &str) -> Result<Option<Value>, PluginError> {
        let url = format!("{}{path}", self.root);
        let response = self
            .client
            .get(&url)
            .bearer_auth(&self.account.token)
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
