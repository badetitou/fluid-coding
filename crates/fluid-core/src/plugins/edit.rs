use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatchHunk {
    /// 1-based line where `old_lines` starts in the original file.
    pub old_start: usize,
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FilePatch {
    pub path: String,
    pub hunks: Vec<PatchHunk>,
    /// Full replacement content. When present, hunks are ignored by the applying layer.
    pub after: Option<String>,
    /// Member repo owning `path`. When absent the applying layer uses the active repo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

impl FilePatch {
    /// Resolve the effective repo key for this patch.
    pub fn repo_key<'a>(&'a self, default_repo: &'a str) -> &'a str {
        self.repo.as_deref().unwrap_or(default_repo)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatchProposal {
    /// Blank ids are assigned by the applying layer when a proposal is stored.
    #[serde(default)]
    pub id: String,
    pub task_key: String,
    pub files: Vec<FilePatch>,
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_checkpoint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    InvalidRange { path: String, start: usize },
    MissingLine { path: String, line: String },
    OverlappingHunks { path: String },
}

impl std::fmt::Display for PatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRange { path, start } => {
                write!(formatter, "{path}: invalid hunk start {start}")
            }
            Self::MissingLine { path, line } => {
                write!(formatter, "{path}: line `{line}` was not found")
            }
            Self::OverlappingHunks { path } => {
                write!(formatter, "{path}: hunks overlap")
            }
        }
    }
}

impl std::error::Error for PatchError {}

/// Apply hunks from bottom to top so earlier edits do not shift later line numbers.
/// pure and deterministic: no filesystem, no process, no LLM.
pub fn apply_hunks(path: &str, source: &str, hunks: &[PatchHunk]) -> Result<String, PatchError> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let ends_with_newline = source.ends_with('\n');
    let mut ordered = hunks.to_vec();
    ordered.sort_by_key(|hunk| std::cmp::Reverse(hunk.old_start));
    let mut last_start = usize::MAX;
    for hunk in &ordered {
        if hunk.old_start == 0 || hunk.old_start > lines.len() + 1 {
            return Err(PatchError::InvalidRange {
                path: path.to_string(),
                start: hunk.old_start,
            });
        }
        if hunk.old_start + hunk.old_lines.len() > last_start {
            return Err(PatchError::OverlappingHunks {
                path: path.to_string(),
            });
        }
        let start = hunk.old_start - 1;
        if start + hunk.old_lines.len() > lines.len() {
            return Err(PatchError::MissingLine {
                path: path.to_string(),
                line: hunk
                    .old_lines
                    .last()
                    .cloned()
                    .unwrap_or_else(|| "<empty>".into()),
            });
        }
        for (offset, expected) in hunk.old_lines.iter().enumerate() {
            let actual = &lines[start + offset];
            if actual.trim() != expected.trim() {
                return Err(PatchError::MissingLine {
                    path: path.to_string(),
                    line: expected.clone(),
                });
            }
        }
        lines.splice(start..start + hunk.old_lines.len(), hunk.new_lines.clone());
        last_start = hunk.old_start;
    }
    let mut result = lines.join("\n");
    if ends_with_newline && !result.is_empty() {
        result.push('\n');
    }
    Ok(result)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    pub id: String,
    pub label: String,
    pub created_at: String,
    /// Original contents keyed by repo-relative path.
    pub files: BTreeMap<String, String>,
    /// Repo shared by all files, or `None` when the checkpoint spans several repos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Per-file repo overrides, keyed like `files`. Absent entries use `repo` or the active repo.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub file_repos: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct CheckpointStore {
    by_id: BTreeMap<String, Checkpoint>,
    sequence: usize,
}

impl CheckpointStore {
    pub fn create(
        &mut self,
        label: impl Into<String>,
        files: BTreeMap<String, String>,
        now: &str,
    ) -> Checkpoint {
        self.create_scoped(label, files, now, None, BTreeMap::new())
    }

    /// Record the repo of every captured file so a restore writes back to the original checkout.
    pub fn create_scoped(
        &mut self,
        label: impl Into<String>,
        files: BTreeMap<String, String>,
        now: &str,
        repo: Option<String>,
        file_repos: BTreeMap<String, String>,
    ) -> Checkpoint {
        self.sequence += 1;
        let checkpoint = Checkpoint {
            id: format!("checkpoint-{}", self.sequence),
            label: label.into(),
            created_at: now.to_string(),
            files,
            repo,
            file_repos,
        };
        self.by_id.insert(checkpoint.id.clone(), checkpoint.clone());
        checkpoint
    }

    pub fn get(&self, id: &str) -> Option<&Checkpoint> {
        self.by_id.get(id)
    }

    pub fn list(&self) -> impl Iterator<Item = &Checkpoint> {
        self.by_id.values()
    }

    pub fn restore(&self, id: &str) -> Option<BTreeMap<String, String>> {
        self.by_id
            .get(id)
            .map(|checkpoint| checkpoint.files.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_hunks_bottom_up() {
        let source = "one\ntwo\nthree\n";
        let patch = [
            PatchHunk {
                old_start: 2,
                old_lines: vec!["two".into()],
                new_lines: vec!["TWO".into(), "inserted".into()],
            },
            PatchHunk {
                old_start: 1,
                old_lines: vec!["one".into()],
                new_lines: vec!["ONE".into()],
            },
        ];
        assert_eq!(
            apply_hunks("a.ts", source, &patch).expect("apply"),
            "ONE\nTWO\ninserted\nthree\n"
        );
    }

    #[test]
    fn rejects_missing_lines_and_overlaps() {
        let source = "a\nb\nc\n";
        assert!(matches!(
            apply_hunks(
                "a.ts",
                source,
                &[PatchHunk {
                    old_start: 2,
                    old_lines: vec!["missing".into()],
                    new_lines: vec!["x".into()],
                }]
            ),
            Err(PatchError::MissingLine { .. })
        ));
        assert!(matches!(
            apply_hunks(
                "a.ts",
                source,
                &[
                    PatchHunk {
                        old_start: 1,
                        old_lines: vec!["a".into(), "b".into()],
                        new_lines: vec!["x".into()],
                    },
                    PatchHunk {
                        old_start: 2,
                        old_lines: vec!["b".into()],
                        new_lines: vec!["y".into()],
                    },
                ]
            ),
            Err(PatchError::OverlappingHunks { .. })
        ));
    }

    #[test]
    fn checkpoints_restore_exact_files() {
        let mut store = CheckpointStore::default();
        let files = BTreeMap::from([("a.ts".to_string(), "old".to_string())]);
        let checkpoint = store.create("before patch", files.clone(), "2026-11-25T12:00:00Z");
        assert_eq!(store.restore(&checkpoint.id), Some(files));
        assert_eq!(store.list().count(), 1);
        assert_eq!(checkpoint.repo, None);
    }

    #[test]
    fn checkpoints_record_repo_per_file() {
        let mut store = CheckpointStore::default();
        let files = BTreeMap::from([
            ("src/a.ts".to_string(), "old".to_string()),
            ("lib/b.rs".to_string(), "old".to_string()),
        ]);
        let repos = BTreeMap::from([
            ("src/a.ts".to_string(), "web".to_string()),
            ("lib/b.rs".to_string(), "core".to_string()),
        ]);
        let checkpoint = store.create_scoped(
            "before multi-repo patch",
            files,
            "2026-11-25T12:00:00Z",
            None,
            repos.clone(),
        );
        assert_eq!(checkpoint.file_repos, repos);
        assert_eq!(store.restore(&checkpoint.id).expect("restore").len(), 2);
    }

    #[test]
    fn file_patch_defaults_to_the_active_repo() {
        let mut patch = FilePatch {
            path: "src/a.ts".into(),
            hunks: Vec::new(),
            after: None,
            repo: None,
        };
        assert_eq!(patch.repo_key("web"), "web");
        patch.repo = Some("core".into());
        assert_eq!(patch.repo_key("web"), "core");
    }
}
