//! The `aiReview` block of the project config and the bounds of one AI review run (#319, ADR-0066).

use serde::{Deserialize, Serialize};

/// Changed files one run sends to the agent when the project does not say otherwise.
pub const DEFAULT_MAX_FILES: u32 = 30;
pub const MAX_MAX_FILES: u32 = 200;
/// Bytes of rendered diff one run sends (200 KiB) when the project does not say otherwise.
pub const DEFAULT_MAX_DIFF_BYTES: u32 = 200 * 1024;
pub const MAX_MAX_DIFF_BYTES: u32 = 2 * 1024 * 1024;
/// Seconds one run may take when the project does not say otherwise.
pub const DEFAULT_TIMEOUT_SECS: u32 = 300;
pub const MAX_TIMEOUT_SECS: u32 = 1_800;
/// Findings one answer lists when the project does not say otherwise.
pub const DEFAULT_MAX_FINDINGS: u32 = 40;
pub const MAX_MAX_FINDINGS: u32 = 200;

/// The `aiReview` block of `.fluid-coding/project.json` (`settings`). Every field is optional: an
/// absent one takes its default, and every value is clamped (see [`AiReviewSettings::budget`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiReviewSettings {
    /// Changed files sent, from 1 to [`MAX_MAX_FILES`]; default [`DEFAULT_MAX_FILES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_files: Option<u32>,
    /// Bytes of diff sent, from 1 KiB to [`MAX_MAX_DIFF_BYTES`]; default [`DEFAULT_MAX_DIFF_BYTES`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_diff_bytes: Option<u32>,
    /// Seconds per run, from 1 to [`MAX_TIMEOUT_SECS`]; default [`DEFAULT_TIMEOUT_SECS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u32>,
    /// Findings listed, from 1 to [`MAX_MAX_FINDINGS`]; default [`DEFAULT_MAX_FINDINGS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_findings: Option<u32>,
}

/// The bounds of one run, after defaults and clamping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct AiReviewBudget {
    pub max_files: u32,
    pub max_diff_bytes: u32,
    pub timeout_secs: u32,
    pub max_findings: u32,
}

impl Default for AiReviewBudget {
    fn default() -> Self {
        AiReviewSettings::default().budget()
    }
}

impl AiReviewSettings {
    /// The budget with defaults for what is absent and every value clamped to its documented range,
    /// so a typo in the config cannot make a run unbounded.
    pub fn budget(&self) -> AiReviewBudget {
        let pick =
            |value: Option<u32>, default: u32, max: u32| value.unwrap_or(default).clamp(1, max);
        AiReviewBudget {
            max_files: pick(self.max_files, DEFAULT_MAX_FILES, MAX_MAX_FILES),
            max_diff_bytes: pick(
                self.max_diff_bytes,
                DEFAULT_MAX_DIFF_BYTES,
                MAX_MAX_DIFF_BYTES,
            )
            .max(1024),
            timeout_secs: pick(self.timeout_secs, DEFAULT_TIMEOUT_SECS, MAX_TIMEOUT_SECS),
            max_findings: pick(self.max_findings, DEFAULT_MAX_FINDINGS, MAX_MAX_FINDINGS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_block_takes_the_documented_defaults() {
        let budget = AiReviewSettings::default().budget();
        assert_eq!(budget.max_files, 30);
        assert_eq!(budget.max_diff_bytes, 200 * 1024);
        assert_eq!(budget.timeout_secs, 300);
        assert_eq!(budget.max_findings, 40);
    }

    #[test]
    fn values_are_clamped_so_a_typo_cannot_make_a_run_unbounded() {
        let settings = AiReviewSettings {
            max_files: Some(0),
            max_diff_bytes: Some(u32::MAX),
            timeout_secs: Some(999_999),
            max_findings: Some(7),
        };
        let budget = settings.budget();
        assert_eq!(budget.max_files, 1);
        assert_eq!(budget.max_diff_bytes, MAX_MAX_DIFF_BYTES);
        assert_eq!(budget.timeout_secs, MAX_TIMEOUT_SECS);
        assert_eq!(budget.max_findings, 7);
        let tiny = AiReviewSettings {
            max_diff_bytes: Some(3),
            ..AiReviewSettings::default()
        };
        assert_eq!(tiny.budget().max_diff_bytes, 1024);
    }

    #[test]
    fn the_block_reads_camel_case() {
        let settings: AiReviewSettings =
            serde_json::from_str(r#"{"maxFiles":5,"timeoutSecs":60}"#).expect("block");
        assert_eq!(settings.budget().max_files, 5);
        assert_eq!(settings.budget().timeout_secs, 60);
        assert_eq!(settings.budget().max_findings, 40);
    }
}
