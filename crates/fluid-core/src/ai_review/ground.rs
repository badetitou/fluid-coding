//! Whether a finding's anchor is on a line of the change (#319): the check that turns "the model said
//! so" into "the line exists in the diff". Pure; it reads the parsed diff and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use super::secret::is_secret_path;
use crate::{FileDiff, plugins::result_shapes::AnnotationSide};

#[derive(Default)]
struct Lines {
    /// Order of the file in the change, to list findings the way the diff lists files.
    order: usize,
    new: BTreeSet<u32>,
    old: BTreeSet<u32>,
}

/// The lines of every changed file: new-side numbers for added and context lines, old-side numbers for
/// removed and context lines. A path is the diff's own (relative to the active repo).
pub struct DiffIndex {
    files: BTreeMap<String, Lines>,
}

/// A path as the diff names it: `./` and backslashes are the model's habits, not part of the name.
pub fn clean_path(path: &str) -> String {
    let path = path.trim().replace('\\', "/");
    path.strip_prefix("./").unwrap_or(&path).to_string()
}

impl DiffIndex {
    pub fn new(files: &[FileDiff]) -> Self {
        let mut index = BTreeMap::new();
        for (order, file) in files.iter().enumerate() {
            // A secret-looking file was never sent: a finding on it is a guess, not a reading.
            if is_secret_path(&file.path) {
                continue;
            }
            let lines: &mut Lines = index.entry(file.path.clone()).or_default();
            lines.order = order;
            for line in &file.lines {
                lines.new.extend(line.new);
                lines.old.extend(line.old);
            }
        }
        Self { files: index }
    }

    /// Whether `line` of `side` of `path` is a line of the change.
    pub fn holds(&self, path: &str, side: AnnotationSide, line: u32) -> bool {
        self.files.get(path).is_some_and(|lines| match side {
            AnnotationSide::New => lines.new.contains(&line),
            AnnotationSide::Old => lines.old.contains(&line),
        })
    }

    /// Position of the file in the diff.
    pub fn order(&self, path: &str) -> usize {
        self.files.get(path).map_or(usize::MAX, |lines| lines.order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_review::test_support::{added, deleted, files, modified, renamed};

    fn index() -> DiffIndex {
        DiffIndex::new(&files(&[
            modified("src/a.rs"),
            deleted("src/gone.rs"),
            renamed("old/name.rs", "new/name.rs"),
            added("src/new.rs", 3),
        ]))
    }

    #[test]
    fn added_and_context_lines_hold_on_the_new_side_only() {
        let index = index();
        for line in [10, 11, 12, 13] {
            assert!(index.holds("src/a.rs", AnnotationSide::New, line), "{line}");
        }
        assert!(
            !index.holds("src/a.rs", AnnotationSide::New, 14),
            "after the hunk"
        );
        assert!(
            !index.holds("src/a.rs", AnnotationSide::New, 9),
            "before the hunk"
        );
        assert!(!index.holds("src/a.rs", AnnotationSide::New, 0));
    }

    #[test]
    fn removed_lines_hold_on_the_old_side() {
        let index = index();
        assert!(
            index.holds("src/a.rs", AnnotationSide::Old, 11),
            "the removed line"
        );
        assert!(!index.holds("src/a.rs", AnnotationSide::Old, 14));
        assert!(
            index.holds("src/gone.rs", AnnotationSide::Old, 2),
            "a deleted file"
        );
        assert!(
            !index.holds("src/gone.rs", AnnotationSide::New, 1),
            "no new side"
        );
    }

    #[test]
    fn a_renamed_file_is_named_by_its_new_path_only() {
        let index = index();
        assert!(index.holds("new/name.rs", AnnotationSide::New, 2));
        assert!(!index.holds("old/name.rs", AnnotationSide::New, 2));
    }

    #[test]
    fn a_path_outside_the_change_holds_nothing() {
        let index = index();
        for path in ["src/other.rs", "../etc/passwd", "", "src"] {
            assert!(!index.holds(path, AnnotationSide::New, 1), "{path}");
        }
        assert_eq!(index.order("src/new.rs"), 3);
        assert_eq!(index.order("nope"), usize::MAX);
    }

    #[test]
    fn model_path_habits_are_cleaned() {
        assert_eq!(clean_path(" ./src\\a.rs "), "src/a.rs");
        assert_eq!(clean_path("src/a.rs"), "src/a.rs");
    }
}
