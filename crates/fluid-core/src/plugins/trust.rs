//! How far an agent may go in a run (ADR-0058): `task` shapes issues, `ask` edits after permission,
//! `auto` edits and runs checks. Legacy values (`propose`, `edit`) are refused, never mapped.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// Trust given to an agent run. Also the project default and the per-repository override.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub enum TrustMode {
    /// Issue-intake conversation: read-only, no file writes, no patches.
    #[default]
    Task,
    /// The agent edits the task worktree after permission.
    Ask,
    /// The agent edits the task worktree and runs checks.
    Auto,
}

/// Wire values accepted for a trust mode, in display order.
pub const TRUST_MODE_VALUES: [&str; 3] = ["task", "ask", "auto"];

impl TrustMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Ask => "ask",
            Self::Auto => "auto",
        }
    }
}

impl fmt::Display for TrustMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A trust value that is not one of [`TRUST_MODE_VALUES`], legacy or unknown.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown trust mode `{value}`; accepted values: task, ask, auto")]
pub struct UnknownTrustMode {
    pub value: String,
}

impl UnknownTrustMode {
    pub fn accepted(&self) -> &'static [&'static str] {
        &TRUST_MODE_VALUES
    }
}

impl FromStr for TrustMode {
    type Err = UnknownTrustMode;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "task" => Ok(Self::Task),
            "ask" => Ok(Self::Ask),
            "auto" => Ok(Self::Auto),
            other => Err(UnknownTrustMode {
                value: other.to_string(),
            }),
        }
    }
}

impl TryFrom<String> for TrustMode {
    type Error = UnknownTrustMode;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_task_ask_auto_with_task_as_default() {
        assert_eq!(TrustMode::default(), TrustMode::Task);
        for (mode, wire) in [
            (TrustMode::Task, "\"task\""),
            (TrustMode::Ask, "\"ask\""),
            (TrustMode::Auto, "\"auto\""),
        ] {
            assert_eq!(serde_json::to_string(&mode).expect("serializes"), wire);
            assert_eq!(
                serde_json::from_str::<TrustMode>(wire).expect("reads"),
                mode
            );
        }
    }

    #[test]
    fn refuses_each_legacy_value_naming_it_and_the_accepted_values() {
        for legacy in ["propose", "edit"] {
            let error = legacy.parse::<TrustMode>().expect_err("legacy refused");
            assert_eq!(error.value, legacy);
            assert_eq!(error.accepted(), &["task", "ask", "auto"]);
            let json = serde_json::from_str::<TrustMode>(&format!("\"{legacy}\""))
                .expect_err("legacy refused on read")
                .to_string();
            assert!(json.contains(&format!("`{legacy}`")), "{json}");
            assert!(json.contains("task, ask, auto"), "{json}");
        }
    }
}
