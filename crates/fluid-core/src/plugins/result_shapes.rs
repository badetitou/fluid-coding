//! Display shapes of `PluginResult.data` for review plugins (ADR-0066 section 1): `groups`,
//! `annotations` and `findings`. The kernel does not read `data`; these structs are the wire
//! contract the zod schemas in `packages/contracts` and the web renderer follow. Invariants (sums,
//! `endLine >= line`, `approximate` forbids `exact`) are checked by the zod schemas, the receiving
//! side. TypeScript is generated from these structs.

use serde::{Deserialize, Serialize};

/// How many files and entities a group holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GroupCounts {
    pub files: u32,
    pub entities: u32,
}

/// Review statuses of one kind of item; the keys are those of ADR-0065's `FileStatus`.
/// `changed` means "changed since viewed". The four statuses sum to `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StatusCounts {
    pub viewed: u32,
    pub skimmed: u32,
    pub changed: u32,
    pub unviewed: u32,
    pub total: u32,
}

/// Progress of a group, counted for files and for entities (an entity inherits its file's status).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GroupProgress {
    pub files: StatusCounts,
    pub entities: StatusCounts,
}

/// Review status of one file, as ADR-0065 names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum GroupFileState {
    Unviewed,
    Viewed,
    Skimmed,
    Changed,
}

/// A changed file, listed in the one cell that owns most of its changed entities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GroupFile {
    /// Repository-relative, `/` separated.
    pub path: String,
    /// Changed entities in this file.
    pub entities: u32,
    /// Absent without review state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub state: Option<GroupFileState>,
}

/// A cell of a layer: the finest group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GroupCell {
    pub id: String,
    pub label: String,
    pub counts: GroupCounts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub progress: Option<GroupProgress>,
    pub files: Vec<GroupFile>,
    pub files_shown: u32,
    pub files_total: u32,
}

/// A layer: cells ordered by unviewed count descending, then id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct GroupLayer {
    pub id: String,
    pub label: String,
    pub counts: GroupCounts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub progress: Option<GroupProgress>,
    pub cells: Vec<GroupCell>,
    pub cells_shown: u32,
    pub cells_total: u32,
}

/// Shape `groups`: a partition of the changed entities, layer then cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginGroups {
    /// Always `"groups"`.
    pub view: String,
    pub by: Vec<String>,
    /// What was grouped, for the empty case.
    pub scope: String,
    pub counts: GroupCounts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub progress: Option<GroupProgress>,
    pub layers: Vec<GroupLayer>,
    pub layers_total: u32,
    /// Files the change only trimmed or deleted: in no cell. Absent when the plugin does not report them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deleted_files: Option<Vec<String>>,
    /// `deleted_files.len()`; `deleted_total` is how many there were before the cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deleted_shown: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deleted_total: Option<u32>,
    /// Changed files with an added line but no placed entity (docs, config, unowned code): counted, in
    /// no cell, so the cell file totals never read as the whole change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub unplaced_files: Option<u32>,
}

/// One chip (a line) or one fold (a line range).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum AnnotationKind {
    Chip,
    Fold,
}

/// Which side of the diff a line number belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum AnnotationSide {
    New,
    Old,
}

/// Why a hunk can be folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum FoldReason {
    Rename,
    Move,
    Deletion,
    Format,
}

/// How sure the producer is. `approximate: true` forbids `exact`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Confidence {
    Exact,
    Likely,
    Low,
}

/// An anchor on a diff line of one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Annotation {
    /// Unique in the answer, stable across runs for the same anchor and kind.
    pub id: String,
    pub path: String,
    pub side: AnnotationSide,
    pub line: u32,
    /// Inclusive end of a fold; `>= line`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub end_line: Option<u32>,
    pub kind: AnnotationKind,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fold_reason: Option<FoldReason>,
    pub confidence: Confidence,
    pub approximate: bool,
    /// The producer's own id, shown on hover.
    pub source: String,
}

/// Shape `annotations`: chips and folds anchored on diff lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginAnnotations {
    /// Always `"annotations"`.
    pub view: String,
    pub scope: String,
    pub annotations: Vec<Annotation>,
    pub shown: u32,
    pub total: u32,
}

/// How a finding was established.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum FindingState {
    Verified,
    Grounded,
    Unverified,
}

/// An annotation plus its source rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Finding {
    #[serde(flatten)]
    pub annotation: Annotation,
    /// Stable `<producer>.<name>`.
    pub rule: String,
    /// One line, at most 120 characters.
    pub rule_summary: String,
    pub state: FindingState,
    /// Same underlying problem across files and runs.
    pub repeat_key: String,
}

/// Findings listed and found for one rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuleCount {
    pub rule: String,
    pub shown: u32,
    pub total: u32,
}

/// What a producer left out of a `findings` answer and why. Nothing is dropped silently: every
/// finding the producer got is either listed, counted in `total`, or counted here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FindingsDropped {
    /// The anchor is not on a line of the change.
    pub ungrounded: u32,
    /// The rule is not in the producer's closed taxonomy.
    pub unknown_rule: u32,
    /// Same rule, anchor and message as a finding already kept.
    pub duplicates: u32,
    /// Not a finding at all: a missing or mistyped field, or an empty message.
    pub malformed: u32,
}

/// Shape `findings`: annotations with their source rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PluginFindings {
    /// Always `"findings"`.
    pub view: String,
    pub scope: String,
    pub findings: Vec<Finding>,
    pub shown: u32,
    pub total: u32,
    pub rules: Vec<RuleCount>,
    /// What the producer dropped before the answer. Absent when the producer does not report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub dropped: Option<FindingsDropped>,
}
