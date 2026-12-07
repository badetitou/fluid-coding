//! Wire types and settings of finding verification.

use serde::{Deserialize, Serialize};

use crate::plugins::result_shapes::{FindingState, PluginFindings};

/// Findings attempted per run when the project does not say otherwise.
pub const DEFAULT_MAX_FINDINGS: u32 = 5;
/// The most findings one run may attempt, whatever the project asks for.
pub const MAX_MAX_FINDINGS: u32 = 25;
/// Seconds one finding may take (agent plus both test runs) when the project does not say otherwise.
pub const DEFAULT_FINDING_TIMEOUT_SECS: u32 = 300;
pub const MAX_FINDING_TIMEOUT_SECS: u32 = 1_800;
/// Seconds a whole run may take when the project does not say otherwise.
pub const DEFAULT_TOTAL_TIMEOUT_SECS: u32 = 900;
pub const MAX_TOTAL_TIMEOUT_SECS: u32 = 3_600;
/// Findings and ids one request may carry (ADR-0066 `findings` per answer).
pub const MAX_VERIFY_FINDINGS: usize = 2_000;
/// An argv element of the test command that is replaced by the test files the agent wrote, one
/// argument each. Without it the whole command runs, after a clean run on the branch (see the server).
pub const TEST_FILES_TOKEN: &str = "{tests}";

/// The `verification` block of the project config (`.fluid-coding/project.json`, `settings`). The
/// test command lives here and nowhere else: never in a request body, never in a finding.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VerificationSettings {
    /// The project's test command as an argv (no shell). Empty means "not configured".
    #[serde(default)]
    pub test_command: Vec<String>,
    /// Agent plugin id for the test-writing turns; the General default agent when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Findings attempted per run, from 1 to [`MAX_MAX_FINDINGS`]; default [`DEFAULT_MAX_FINDINGS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_findings: Option<u32>,
    /// Seconds per finding, from 1 to [`MAX_FINDING_TIMEOUT_SECS`]; default [`DEFAULT_FINDING_TIMEOUT_SECS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding_timeout_secs: Option<u32>,
    /// Seconds per run, from 1 to [`MAX_TOTAL_TIMEOUT_SECS`]; default [`DEFAULT_TOTAL_TIMEOUT_SECS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_timeout_secs: Option<u32>,
}

/// The bounds of one run, after defaults and clamping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VerifyBudget {
    pub max_findings: u32,
    pub finding_timeout_secs: u32,
    pub total_timeout_secs: u32,
}

impl VerificationSettings {
    /// The budget with defaults for what is absent and every value clamped to its documented range,
    /// so a typo in the config cannot make a run unbounded.
    pub fn budget(&self) -> VerifyBudget {
        let pick =
            |value: Option<u32>, default: u32, max: u32| value.unwrap_or(default).clamp(1, max);
        VerifyBudget {
            max_findings: pick(self.max_findings, DEFAULT_MAX_FINDINGS, MAX_MAX_FINDINGS),
            finding_timeout_secs: pick(
                self.finding_timeout_secs,
                DEFAULT_FINDING_TIMEOUT_SECS,
                MAX_FINDING_TIMEOUT_SECS,
            ),
            total_timeout_secs: pick(
                self.total_timeout_secs,
                DEFAULT_TOTAL_TIMEOUT_SECS,
                MAX_TOTAL_TIMEOUT_SECS,
            ),
        }
    }
}

/// `POST /api/review/verify`. The findings come from the answer (nothing stores them server side);
/// `findingIds` narrows it. There is no field for a command, a path or a budget: unknown fields are
/// refused, so the test command can only come from the project config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VerifyRequest {
    pub answer: PluginFindings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub finding_ids: Option<Vec<String>>,
}

/// Why a verification could not be done. Never silent: it is on the finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum VerifyErrorCode {
    /// The finding, or the whole run, ran out of time.
    Timeout,
    /// No agent could be resolved or it failed to answer.
    AgentUnavailable,
    /// The project config has no test command.
    NoTestCommand,
    /// The test command could not run (not found, not executable, worktree or git failure).
    TestInfraError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VerifyError {
    pub code: VerifyErrorCode,
    pub message: String,
}

impl VerifyError {
    pub fn new(code: VerifyErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// The state of one finding after verification, with the reason it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FindingVerification {
    pub id: String,
    pub state: FindingState,
    pub reason: String,
    /// True when a test was written and run for this finding (or tried to be).
    pub attempted: bool,
    /// Set when the attempt failed for a reason that is not "the finding is wrong".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub error: Option<VerifyError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct VerifyResponse {
    pub scope: String,
    pub budget: VerifyBudget,
    /// Findings a test was tried for.
    pub attempted: u32,
    /// One entry per considered finding, in request order. Nothing is dropped: a finding past the
    /// budget is listed as not attempted. The ledger is not touched.
    pub results: Vec<FindingVerification>,
}
