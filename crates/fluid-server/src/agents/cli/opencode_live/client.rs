//! The HTTP and server-sent-event calls of one opencode server (ADR-0042). Errors are plain text
//! here; the run turns them into a `PluginError` with the step that failed.

use std::collections::BTreeMap;

use fluid_core::AnswerValue;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};

/// The user name opencode's server expects with its generated password.
const USER: &str = "opencode";

pub(super) struct Client {
    http: reqwest::Client,
    base: String,
    password: String,
}

impl Client {
    pub(super) fn new(base_url: &str, password: &str) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            http,
            base: base_url.trim_end_matches('/').to_string(),
            password: password.to_string(),
        })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.base))
            .basic_auth(USER, Some(&self.password))
    }

    /// Opens the event stream. Call it before the prompt, so no event of the run is missed.
    pub(super) async fn subscribe(&self) -> Result<EventStream, String> {
        let response = self
            .request(Method::GET, "/api/event")
            .send()
            .await
            .map_err(|error| error.to_string())?;
        check(response.status(), "subscribe to events")?;
        Ok(EventStream {
            response,
            buffer: Vec::new(),
        })
    }

    /// Creates a session and returns its id.
    pub(super) async fn create_session(&self, body: &Value) -> Result<String, String> {
        let response = self
            .request(Method::POST, "/api/session")
            .json(body)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        check(response.status(), "create a session")?;
        let value: Value = response.json().await.map_err(|error| error.to_string())?;
        value
            .pointer("/data/id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "the server returned no session id".to_string())
    }

    pub(super) async fn send_prompt(&self, session: &str, text: &str) -> Result<(), String> {
        let response = self
            .request(Method::POST, &format!("/api/session/{session}/prompt"))
            .json(&json!({ "text": text }))
            .send()
            .await
            .map_err(|error| error.to_string())?;
        check(response.status(), "send the prompt")
    }

    /// Answers a permission request: approve once, or reject it.
    pub(super) async fn reply_permission(
        &self,
        session: &str,
        permission: &str,
        approve: bool,
    ) -> Result<(), String> {
        let decision = if approve { "once" } else { "reject" };
        let response = self
            .request(
                Method::POST,
                &format!("/api/session/{session}/permission/{permission}/reply"),
            )
            .json(&json!({ "decision": decision }))
            .send()
            .await
            .map_err(|error| error.to_string())?;
        check(response.status(), "answer a permission request")
    }
}

impl Client {
    /// Answers a question the agent asked through its form (ADR-0044).
    pub(super) async fn reply_question(
        &self,
        session: &str,
        form: &str,
        answer: &BTreeMap<String, AnswerValue>,
    ) -> Result<(), String> {
        let response = self
            .request(
                Method::POST,
                &format!("/api/session/{session}/form/{form}/reply"),
            )
            .json(&json!({ "answer": answer }))
            .send()
            .await
            .map_err(|error| error.to_string())?;
        check(response.status(), "answer a question")
    }
}

fn check(status: StatusCode, step: &str) -> Result<(), String> {
    if status.is_success() {
        Ok(())
    } else {
        Err(format!("could not {step} (HTTP {})", status.as_u16()))
    }
}

/// The server-sent events of one subscription. Each `data:` line is one JSON event.
pub(super) struct EventStream {
    response: reqwest::Response,
    buffer: Vec<u8>,
}

impl EventStream {
    /// The next event; `None` when the server closes the stream.
    pub(super) async fn next(&mut self) -> Option<Result<Value, String>> {
        loop {
            while let Some(line) = take_line(&mut self.buffer) {
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data.is_empty() {
                    continue;
                }
                return Some(serde_json::from_str(data).map_err(|error| error.to_string()));
            }
            match self.response.chunk().await {
                Ok(Some(bytes)) => self.buffer.extend_from_slice(&bytes),
                Ok(None) => return None,
                Err(error) => return Some(Err(error.to_string())),
            }
        }
    }
}

/// The first complete line of the buffer, without its line break.
fn take_line(buffer: &mut Vec<u8>) -> Option<String> {
    let end = buffer.iter().position(|byte| *byte == b'\n')?;
    let line: Vec<u8> = buffer.drain(..=end).collect();
    Some(String::from_utf8_lossy(&line).trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_come_out_whole_even_when_chunks_split_them() {
        let mut buffer = b"data: {\"a\":".to_vec();
        assert_eq!(take_line(&mut buffer), None);
        buffer.extend_from_slice(b"1}\n\n: heartbeat\n");
        assert_eq!(take_line(&mut buffer).as_deref(), Some("data: {\"a\":1}"));
        assert_eq!(take_line(&mut buffer).as_deref(), Some(""));
        assert_eq!(take_line(&mut buffer).as_deref(), Some(": heartbeat"));
        assert!(buffer.is_empty());
    }
}
