//! Shared builders for the AI review tests: unified diffs read through the real parser.

use crate::{FileDiff, parse_unified_diff};

/// A modified file whose one hunk `@@ -10,3 +10,4 @@` holds context 10, a removed old 11, added 11 and 12,
/// and context 13 (new numbering).
pub fn modified(path: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\nindex 111..222 100644\n--- a/{path}\n+++ b/{path}\n\
         @@ -10,3 +10,4 @@ fn f()\n keep\n-old\n+new one\n+new two\n tail\n"
    )
}

/// A deleted file with two removed lines (old 1 and 2).
pub fn deleted(path: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\ndeleted file mode 100644\nindex 111..000\n--- a/{path}\n+++ /dev/null\n\
         @@ -1,2 +0,0 @@\n-gone one\n-gone two\n"
    )
}

/// A file renamed from `from` to `to` with one added line; git names the new path on the `b/` side.
pub fn renamed(from: &str, to: &str) -> String {
    format!(
        "diff --git a/{from} b/{to}\nsimilarity index 80%\nrename from {from}\nrename to {to}\n\
         index 111..222 100644\n--- a/{from}\n+++ b/{to}\n@@ -1,2 +1,3 @@\n same\n+added\n same2\n"
    )
}

/// A new file of `lines` added lines.
pub fn added(path: &str, lines: usize) -> String {
    let body: String = (1..=lines).map(|n| format!("+line {n}\n")).collect();
    format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\nindex 000..222\n--- /dev/null\n+++ b/{path}\n\
         @@ -0,0 +1,{lines} @@\n{body}"
    )
}

pub fn files(patches: &[String]) -> Vec<FileDiff> {
    parse_unified_diff(&patches.concat(), "")
}
