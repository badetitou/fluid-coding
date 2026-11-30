//! HTTP side of the `delegate` tool.
//!
//! Contract with fluid-server (ADR-0054 decision 5):
//!
//! ```text
//! POST <server>/api/runs/<run>/delegate
//! Authorization: Bearer <FLUID_MCP_TOKEN>        (no Origin header)
//! Content-Type: application/json
//! { "member": string, "task": string }
//!
//! 200                { "answer": string }
//! 4xx / 5xx          { "error": { "code": string, "message": string } }
//! ```
//!
//! The route answers only when the member has finished, which can take many minutes. A refused
//! connection means the app is not running. Anything else that is not the shapes above is reported
//! with code `http_<status>` or `bad_response`.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{config::BridgeConfig, error::BridgeError};

/// A failed delegation, shown to the agent as an MCP tool error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegateFailure {
    pub code: String,
    pub message: String,
}

impl DelegateFailure {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }

    pub fn render(&self) -> String {
        format!("{}: {}", self.code, self.message)
    }
}

#[derive(Serialize)]
struct Request<'a> {
    member: &'a str,
    task: &'a str,
}

#[derive(Deserialize)]
struct Answer {
    answer: String,
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Deserialize)]
struct ErrorBody {
    code: String,
    message: String,
}

#[derive(Clone)]
pub struct DelegateClient {
    http: reqwest::Client,
    url: String,
    token: String,
}

impl DelegateClient {
    pub fn new(config: &BridgeConfig) -> Result<Self, BridgeError> {
        let mut builder = reqwest::Client::builder().connect_timeout(Duration::from_secs(10));
        if let Some(timeout) = config.timeout {
            builder = builder.timeout(timeout);
        }
        Ok(Self {
            http: builder.build()?,
            url: format!("{}/api/runs/{}/delegate", config.server, config.run),
            token: config.token.clone(),
        })
    }

    pub async fn delegate(&self, member: &str, task: &str) -> Result<String, DelegateFailure> {
        let response = self
            .http
            .post(&self.url)
            .bearer_auth(&self.token)
            .json(&Request { member, task })
            .send()
            .await
            .map_err(transport_failure)?;
        let status = response.status();
        let body = response.bytes().await.map_err(transport_failure)?;
        if status.is_success() {
            return serde_json::from_slice::<Answer>(&body)
                .map(|a| a.answer)
                .map_err(|e| {
                    tracing::warn!(%e, "delegate answer was not valid JSON");
                    DelegateFailure::new(
                        "bad_response",
                        "the server answer had an unexpected shape",
                    )
                });
        }
        Err(match serde_json::from_slice::<ErrorEnvelope>(&body) {
            Ok(env) => DelegateFailure::new(&env.error.code, env.error.message),
            Err(_) => DelegateFailure::new(
                &format!("http_{}", status.as_u16()),
                String::from_utf8_lossy(&body)
                    .chars()
                    .take(500)
                    .collect::<String>(),
            ),
        })
    }
}

fn transport_failure(error: reqwest::Error) -> DelegateFailure {
    if error.is_connect() {
        return DelegateFailure::new("not_running", "fluid-coding is not running");
    }
    if error.is_timeout() {
        return DelegateFailure::new("timeout", "the delegation timed out");
    }
    tracing::warn!(%error, "delegate request failed");
    DelegateFailure::new("request_failed", error.without_url().to_string())
}
