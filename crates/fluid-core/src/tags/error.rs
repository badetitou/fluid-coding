//! Typed tag errors: an invalid pattern or definition is never a silent failure (ADR-0070).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagErrorCode {
    EmptyPattern,
    InvalidGlob,
    InvalidRegex,
    EmptyTarget,
    EmptyName,
    EmptyScope,
    InvalidId,
    DuplicateId,
    UnknownConcept,
    UnknownTag,
    InvalidColor,
    InvalidPattern,
    ReadOnly,
    InvalidProvided,
}

/// One refusal, with where it applies (a rule id, a tag id, a concept id) when there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{message}")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagError {
    pub code: TagErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
}

impl TagError {
    pub fn new(code: TagErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            subject: None,
        }
    }

    pub fn on(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }
}
