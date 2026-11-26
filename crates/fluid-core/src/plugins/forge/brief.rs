//! Map a forge review onto the Change Brief vocabulary.

use super::types::*;
use crate::change::{
    CellChanges, ChangeBrief, CheckResult, CheckStatus, FileChange, FileStatus, SymbolChanges,
    TagChanges, assess_risk,
};

/// Map a forge review onto the existing Change Brief vocabulary. Facts only: no body, commit
/// message or reviewer opinion becomes evidence; checks contribute their URL as evidence.
pub fn to_change_brief(detail: &ForgeReviewDetail) -> serde_json::Value {
    let files: Vec<FileChange> = detail
        .files
        .iter()
        .map(|file| FileChange {
            path: file.path.clone(),
            old_path: None,
            status: match file.status {
                ForgeFileStatus::Added => FileStatus::Added,
                ForgeFileStatus::Modified => FileStatus::Modified,
                ForgeFileStatus::Removed => FileStatus::Deleted,
                ForgeFileStatus::Renamed => FileStatus::Renamed,
            },
            additions: file.additions,
            deletions: file.deletions,
            binary: false,
        })
        .collect();
    let checks: Vec<CheckResult> = detail
        .checks
        .iter()
        .map(|check| CheckResult {
            id: check.name.clone(),
            label: check.name.clone(),
            status: match check.status {
                ForgeCheckStatus::Passed => CheckStatus::Pass,
                ForgeCheckStatus::Failed => CheckStatus::Fail,
                ForgeCheckStatus::Pending => CheckStatus::Warn,
                ForgeCheckStatus::Unknown => CheckStatus::Skip,
            },
            message: None,
            evidence: check.url.iter().cloned().collect(),
        })
        .collect();
    let risk = assess_risk(&checks, &[]);
    let brief = ChangeBrief {
        version: 1,
        id: detail.summary.id.clone(),
        base: detail.summary.target_branch.clone(),
        head: Some(detail.summary.source_branch.clone()),
        created_at: detail.summary.updated_at.clone(),
        files,
        symbols: SymbolChanges::default(),
        cells: CellChanges::default(),
        tags: TagChanges::default(),
        checks,
        risk,
        intent: None,
        narrative: None,
    };
    serde_json::to_value(brief).expect("ChangeBrief is always serializable")
}
