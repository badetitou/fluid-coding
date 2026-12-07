//! Pure parser for `git diff` unified output. Git itself runs in `fluid-index`; this module only
//! reads the text it produced, so it stays I/O-free and compiles to wasm.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiffStatus {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiffLineKind {
    Ctx,
    Add,
    Del,
    Hunk,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: DiffLineKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub status: DiffStatus,
    pub additions: u32,
    pub deletions: u32,
    pub lines: Vec<DiffLine>,
}

/// Parses `git diff` output. `prefix` is prepended to each path: the repo's directory in the workspace
/// root, so paths match the Model, the review state and every analysis (the one path form, #311). An
/// empty prefix (a repo at the root) leaves the git path as it is.
pub fn parse_unified_diff(patch: &str, prefix: &str) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = Vec::new();
    let mut old_line = 0u32;
    let mut new_line = 0u32;

    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let path = rest
                .rsplit_once(" b/")
                .map(|(_, path)| path.to_string())
                .unwrap_or_else(|| rest.to_string());
            files.push(FileDiff {
                path: if prefix.is_empty() {
                    path
                } else {
                    format!("{prefix}/{path}")
                },
                status: DiffStatus::Modified,
                additions: 0,
                deletions: 0,
                lines: Vec::new(),
            });
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        if line.starts_with("new file mode") {
            file.status = DiffStatus::Added;
        } else if line.starts_with("deleted file mode") {
            file.status = DiffStatus::Deleted;
        } else if let Some(header) = line.strip_prefix("@@ ") {
            let (old_start, new_start) = parse_hunk_header(header);
            old_line = old_start;
            new_line = new_start;
            file.lines.push(DiffLine {
                kind: DiffLineKind::Hunk,
                old: None,
                new: None,
                text: format!("@@ {header}"),
            });
        } else if line.starts_with("+++") || line.starts_with("---") || line.starts_with("index ") {
            continue;
        } else if let Some(text) = line.strip_prefix('+') {
            file.additions += 1;
            file.lines.push(DiffLine {
                kind: DiffLineKind::Add,
                old: None,
                new: Some(new_line),
                text: text.to_string(),
            });
            new_line += 1;
        } else if let Some(text) = line.strip_prefix('-') {
            file.deletions += 1;
            file.lines.push(DiffLine {
                kind: DiffLineKind::Del,
                old: Some(old_line),
                new: None,
                text: text.to_string(),
            });
            old_line += 1;
        } else if let Some(text) = line.strip_prefix(' ') {
            file.lines.push(DiffLine {
                kind: DiffLineKind::Ctx,
                old: Some(old_line),
                new: Some(new_line),
                text: text.to_string(),
            });
            old_line += 1;
            new_line += 1;
        }
    }
    files
}

/// `-12,3 +14,4 @@ fn name` → (12, 14). A missing start defaults to 1 as git does.
fn parse_hunk_header(header: &str) -> (u32, u32) {
    let mut parts = header.split_whitespace();
    let old = parts.next().and_then(|value| parse_start(value, '-'));
    let new = parts.next().and_then(|value| parse_start(value, '+'));
    (old.unwrap_or(1), new.unwrap_or(1))
}

fn parse_start(value: &str, sign: char) -> Option<u32> {
    let value = value.strip_prefix(sign)?;
    value.split(',').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "diff --git a/src/a.rs b/src/a.rs
index 111..222 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -2,3 +2,3 @@ fn main() {
 keep
-old line
+new line
 tail
diff --git a/src/new.rs b/src/new.rs
new file mode 100644
--- /dev/null
+++ b/src/new.rs
@@ -0,0 +1,1 @@
+hello
";

    #[test]
    fn counts_additions_and_deletions_per_file() {
        let files = parse_unified_diff(PATCH, "model");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "model/src/a.rs");
        assert_eq!((files[0].additions, files[0].deletions), (1, 1));
        assert_eq!(files[0].status, DiffStatus::Modified);
    }

    #[test]
    fn numbers_context_and_changed_lines_from_the_hunk_start() {
        let files = parse_unified_diff(PATCH, "model");
        let lines = &files[0].lines;
        assert_eq!(lines[0].kind, DiffLineKind::Hunk);
        assert_eq!(
            lines[1],
            DiffLine {
                kind: DiffLineKind::Ctx,
                old: Some(2),
                new: Some(2),
                text: "keep".into()
            }
        );
        assert_eq!(
            lines[2],
            DiffLine {
                kind: DiffLineKind::Del,
                old: Some(3),
                new: None,
                text: "old line".into()
            }
        );
        assert_eq!(
            lines[3],
            DiffLine {
                kind: DiffLineKind::Add,
                old: None,
                new: Some(3),
                text: "new line".into()
            }
        );
    }

    #[test]
    fn detects_added_files() {
        let files = parse_unified_diff(PATCH, "model");
        assert_eq!(files[1].status, DiffStatus::Added);
        assert_eq!(files[1].path, "model/src/new.rs");
        assert_eq!(files[1].additions, 1);
    }

    #[test]
    fn empty_output_yields_no_files() {
        assert!(parse_unified_diff("", "model").is_empty());
    }
}
