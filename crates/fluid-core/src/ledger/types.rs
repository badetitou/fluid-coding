//! Stored and wire types of the Finding Ledger. Personal, per project: `.fluid-coding/ledger/feedback.json`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::plugins::result_shapes::{Finding, RuleCount};

/// Format version of the ledger file and of the response.
pub const LEDGER_VERSION: u32 = 1;

/// A rule needs at least this many verdicts before it can go on probation: one bad finding is not a trend.
pub const PROBATION_MIN_VERDICTS: u32 = 5;

/// A rule goes on probation when `notUseful * 100 >= total * this` (so 60 means 60% or more).
/// "Not a problem" verdicts are not counted as not useful: the finding was right to be raised, the
/// reviewer only judged it harmless, so the rule is not punished for it (conservative default).
pub const PROBATION_NOT_USEFUL_PERCENT: u32 = 60;

/// Findings of one rule listed in a view; the rest are counted (ADR-0066 `findingsPerRule`).
pub const FINDINGS_PER_RULE: usize = 30;

/// Findings of a collapsed (probation) rule shown as an expandable sample, so the reviewer can still
/// judge the rule and lift it with a `useful` verdict.
pub const COLLAPSED_SAMPLE: usize = 3;

/// Most verdicts one ledger keeps; `rule` and `repeatKey` come from the client unvalidated (localhost,
/// single user), so the count is bounded instead.
pub const MAX_LEDGER_ENTRIES: usize = 5000;

/// The reviewer's verdict on one finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Verdict {
    Useful,
    NotUseful,
    NotAProblem,
}

/// One recorded verdict, keyed by finding id in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FeedbackEntry {
    pub finding_id: String,
    pub rule: String,
    /// Same underlying problem across files and runs; a dismissed repeat key hides its findings.
    pub repeat_key: String,
    pub verdict: Verdict,
    /// RFC 3339 UTC, stamped by the server.
    pub at: String,
}

/// The ledger file body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredLedger {
    pub version: u32,
    pub revision: u64,
    /// Findings of a file are withheld until the file has a review mark.
    #[serde(default)]
    pub blind_first: bool,
    pub entries: BTreeMap<String, FeedbackEntry>,
}

impl StoredLedger {
    pub fn empty() -> Self {
        Self {
            version: LEDGER_VERSION,
            revision: 0,
            blind_first: false,
            entries: BTreeMap::new(),
        }
    }
}

/// Whether a rule is listed normally or collapsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Probation {
    Active,
    Probation,
}

/// Verdict counts and the derived state of one rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleFeedback {
    pub rule: String,
    pub useful: u32,
    pub not_useful: u32,
    pub not_a_problem: u32,
    /// Verdicts recorded for the rule.
    pub total: u32,
    /// `notUseful / total`, `0` without verdicts.
    pub not_useful_rate: f64,
    pub probation: Probation,
    /// Why the rule is on probation; `null` when active.
    pub reason: Option<String>,
}

/// `GET` and `PUT /api/review/ledger`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LedgerResponse {
    pub version: u32,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub revision: u64,
    /// True when an unreadable file was set aside and the ledger started empty.
    pub recovered: bool,
    pub blind_first: bool,
    pub rules: Vec<RuleFeedback>,
    pub entries: Vec<FeedbackEntry>,
}

/// One operation of a `PUT`. The client never sends a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum LedgerOp {
    #[serde(rename_all = "camelCase")]
    Record {
        finding_id: String,
        rule: String,
        repeat_key: String,
        verdict: Verdict,
    },
    #[serde(rename_all = "camelCase")]
    Clear { finding_id: String },
    /// Forgets every verdict of the rule: the way off probation.
    #[serde(rename_all = "camelCase")]
    ClearRule { rule: String },
    #[serde(rename_all = "camelCase")]
    SetBlindFirst { on: bool },
}

/// `PUT /api/review/ledger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LedgerRequest {
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub if_revision: Option<u64>,
    pub ops: Vec<LedgerOp>,
}

/// Findings of one file withheld by blind first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct WithheldFile {
    pub path: String,
    pub count: u32,
}

/// One rule in a ledger view: the plugin's count plus the ledger's state and, if collapsed, why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LedgerRuleView {
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub count: RuleCount,
    pub feedback: RuleFeedback,
    /// Set when the rule's findings are collapsed (probation); they are counted, not listed.
    pub collapsed_reason: Option<String>,
    /// Up to [`COLLAPSED_SAMPLE`] findings of a collapsed rule, for an expandable group; empty otherwise.
    pub sample: Vec<Finding>,
}

/// A repeat key hidden by an earlier verdict, with the verdict ids to `clear` to undo it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DismissedKey {
    pub rule: String,
    pub repeat_key: String,
    /// Findings of this answer hidden by it.
    pub count: u32,
    /// Ids of the dismissing verdicts in the ledger.
    pub finding_ids: Vec<String>,
}

/// `POST /api/review/ledger/view`: findings after blind first, dismissal and the per-rule cut.
/// Nothing is dropped silently: every finding is listed, counted in `rules`, `dismissed` or `withheld`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct LedgerFindings {
    pub scope: String,
    pub blind_first: bool,
    pub findings: Vec<Finding>,
    pub shown: u32,
    /// Findings that passed blind first and dismissal (listed or counted in `rules`).
    pub total: u32,
    pub rules: Vec<LedgerRuleView>,
    /// Withheld until the file has a review mark, by file.
    pub withheld: Vec<WithheldFile>,
    /// Hidden because the reviewer dismissed the same rule and repeat key before.
    pub dismissed: u32,
    /// What was dismissed, so it can be shown and undone.
    pub dismissed_keys: Vec<DismissedKey>,
}
