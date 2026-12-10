//! Wire types for `GET /api/inspect?key=<entity key>` (ADR-0067).
//!
//! The kernel resolves a Model entity key, builds the header, and asks each plugin that declares
//! `inspect` sections for its data. A section's `data` is one of the ADR-0066 display shapes
//! (`metrics`, `table`, `groups`); the kernel does not read it. TypeScript is generated from these
//! structs.

use std::{future::Future, pin::Pin};

use serde::{Deserialize, Serialize};

/// What the window shows before any section: who the entity is and where it lives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InspectHeader {
    /// The Model entity key (`docs/contracts/wire.md`, "Stable keys").
    pub key: String,
    pub name: String,
    /// The entity kind (`method`, `struct`, `namespace`, ...).
    pub kind: String,
    /// Names of the containers from the root down to the entity's parent.
    pub container: Vec<String>,
    /// Repository-relative, `/` separated; absent for a container without a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub file: Option<String>,
    /// 1-based line of the declaration, when the Model has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub line: Option<u32>,
}

/// Where one section stands. A section never fails the endpoint: it carries its own state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum InspectSectionState {
    Ready,
    /// The plugin could not compute the section; see `problem`.
    Failed,
    /// The plugin cannot answer for this entity or this Model; see `problem`.
    Unsupported,
}

/// A typed refusal: a stable snake_case `code` plus a message for humans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InspectProblem {
    pub code: String,
    pub message: String,
}

/// One section contributed by a plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InspectSection {
    /// Unique per plugin; the pair (`source`, `id`) is unique in an answer.
    pub id: String,
    pub title: String,
    /// The id of the plugin that produced the section.
    pub source: String,
    pub state: InspectSectionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub problem: Option<InspectProblem>,
    /// One of the ADR-0066 display shapes; `null` unless the state is `ready`.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub data: serde_json::Value,
}

/// The `/api/inspect` answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct InspectResponse {
    pub header: InspectHeader,
    /// In manifest order.
    pub sections: Vec<InspectSection>,
    /// The Model generation the answer was computed from.
    pub generation: String,
}

/// What the kernel asks a plugin for one section (`entity.section`, ADR-0067).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectSectionRequest {
    /// The section id the plugin declared in its manifest.
    pub section: String,
    pub key: String,
    pub kind: String,
    /// The Model generation the answer must describe.
    pub generation: String,
}

/// A plugin's answer for one section; `problem` is set unless the state is `ready`.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectSectionAnswer {
    pub state: InspectSectionState,
    pub problem: Option<InspectProblem>,
    pub data: serde_json::Value,
}

impl InspectSectionAnswer {
    pub fn ready(data: serde_json::Value) -> Self {
        Self {
            state: InspectSectionState::Ready,
            problem: None,
            data,
        }
    }

    pub fn unsupported(code: &str, message: impl Into<String>) -> Self {
        Self::refused(InspectSectionState::Unsupported, code, message)
    }

    pub fn refused(state: InspectSectionState, code: &str, message: impl Into<String>) -> Self {
        Self {
            state,
            problem: Some(InspectProblem {
                code: code.into(),
                message: message.into(),
            }),
            data: serde_json::Value::Null,
        }
    }
}

/// The boxed future of `AnalysisPort::inspect_section`. It cannot fail: a failure is a `failed` answer.
pub type InspectFuture<'a> = Pin<Box<dyn Future<Output = InspectSectionAnswer> + Send + 'a>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_fixture_round_trips() {
        let text = include_str!("../../../fixtures/contracts/inspect.json");
        let response: InspectResponse = serde_json::from_str(text).expect("fixture parses");
        assert_eq!(response.sections.len(), 3);
        assert_eq!(response.sections[1].state, InspectSectionState::Failed);
        let again = serde_json::to_value(&response).expect("serializes");
        let original: serde_json::Value = serde_json::from_str(text).expect("json");
        assert_eq!(again, original);
    }
}
