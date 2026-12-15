//! Opt-in content capture levels for session traces (ADR-0085, ADR-0027).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// One kind of sensitive content a trace may keep. The default is the empty set: none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaptureLevel {
    /// `gen_ai.tool.call.arguments`.
    ToolArgs,
    /// `gen_ai.input.messages`, `gen_ai.output.messages`, `gen_ai.system_instructions`.
    Messages,
    /// `gen_ai.tool.call.result`.
    Results,
}

pub type CaptureLevels = BTreeSet<CaptureLevel>;

/// Every level: what a legacy `captureGenAiContent: true` meant.
fn all_levels() -> CaptureLevels {
    [
        CaptureLevel::ToolArgs,
        CaptureLevel::Messages,
        CaptureLevel::Results,
    ]
    .into_iter()
    .collect()
}

/// The levels a legacy boolean maps to: all three for `true`, none for `false`.
pub(super) fn from_legacy(enabled: bool) -> CaptureLevels {
    if enabled {
        all_levels()
    } else {
        CaptureLevels::new()
    }
}
