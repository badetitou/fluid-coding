//! Wire and stored types of the review progress state (ADR-0065). Pure: time and hashes are inputs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Format version of the state file and of the response.
pub const REVIEW_STATE_VERSION: u32 = 1;

/// What identifies one review: all four fields come from the server's active review target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewKey {
    pub project: String,
    /// Repo path relative to the project root; `.` for a single repo.
    pub repo: String,
    /// The resolved base ref name, e.g. `main`.
    pub base: String,
    pub branch: String,
}

impl ReviewKey {
    /// The four fields joined by NUL, the input of the state file name.
    pub fn joined(&self) -> String {
        format!(
            "{}\0{}\0{}\0{}",
            self.project, self.repo, self.base, self.branch
        )
    }
}

/// `skimmed` means "looked, not read". There is no `unviewed` kind: no mark means unviewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum MarkKind {
    Viewed,
    Skimmed,
}

/// A mark as stored on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMark {
    pub kind: MarkKind,
    /// sha256 of the file when marked; `None` when the file was deleted by the change.
    pub hash: Option<String>,
    /// RFC 3339 UTC.
    pub at: String,
    pub head_at_mark: Option<String>,
}

/// The state file body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredState {
    pub version: u32,
    pub key: ReviewKey,
    pub revision: u64,
    pub marks: BTreeMap<String, StoredMark>,
}

impl StoredState {
    pub fn empty(key: ReviewKey) -> Self {
        Self {
            version: REVIEW_STATE_VERSION,
            key,
            revision: 0,
            marks: BTreeMap::new(),
        }
    }
}

/// Status of a changed file, derived on every read and never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ReviewStatus {
    Unviewed,
    Viewed,
    Skimmed,
    /// Marked, then the file changed: "changed since viewed".
    Changed,
}

/// Counts by status; `total` is their sum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewCounts {
    pub total: u32,
    pub unviewed: u32,
    pub viewed: u32,
    pub skimmed: u32,
    pub changed: u32,
}

/// File-level counts (`files` is the number of changed files).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewTotals {
    pub files: u32,
    pub unviewed: u32,
    pub viewed: u32,
    pub skimmed: u32,
    pub changed: u32,
}

/// One changed file with its derived status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewFile {
    pub path: String,
    pub status: ReviewStatus,
    /// The mark's kind; `null` without a mark.
    pub kind: Option<MarkKind>,
    /// The file's current hash; `null` if deleted. The stored mark hash is not exposed.
    pub hash: Option<String>,
    pub marked_at: Option<String>,
    pub head_at_mark: Option<String>,
    /// The path the mark was made on, when it followed an `exact` file move (ADR-0065, ADR-0086).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub moved_from: Option<String>,
}

/// A mark whose path left the change set. Kept until cleared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewOrphan {
    pub path: String,
    pub kind: MarkKind,
    pub marked_at: String,
}

/// Changed entities of one layer by file status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewLayerRollup {
    pub layer: String,
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub counts: ReviewCounts,
}

/// Changed entities of one Structure cell by file status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewCellRollup {
    pub layer: String,
    /// The cell's domain.
    pub cell: String,
    #[serde(flatten)]
    #[cfg_attr(feature = "ts", ts(flatten))]
    pub counts: ReviewCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewRollups {
    pub layers: Vec<ReviewLayerRollup>,
    pub cells: Vec<ReviewCellRollup>,
}

/// `GET /api/review/state` and the answer of `PUT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewStateResponse {
    pub version: u32,
    pub key: ReviewKey,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub revision: u64,
    /// True when an unreadable state file was set aside and the state started empty.
    pub recovered: bool,
    pub totals: ReviewTotals,
    pub files: Vec<ReviewFile>,
    pub orphans: Vec<ReviewOrphan>,
    /// `null` while Structure is not computed.
    pub rollups: Option<ReviewRollups>,
}

/// One operation of a `PUT`. The client never sends a hash or a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ReviewStateOp {
    Mark { path: String, kind: MarkKind },
    Clear { path: String },
}

/// `PUT /api/review/state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ReviewStateRequest {
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub if_revision: Option<u64>,
    pub ops: Vec<ReviewStateOp>,
}
