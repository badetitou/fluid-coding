//! Pure shaping of changed files into the Changes view tree. No git, no filesystem, no runtime:
//! the same function compiles to native and wasm and only reads the diffs it is given.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::diff::{DiffStatus, FileDiff};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeNodeKind {
    Folder,
    File,
}

/// One row of the tree. Folder labels include the collapsed chain and a trailing slash; file
/// labels are the basename. `path` always keeps the full relative path for tooltips and selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeTreeNode {
    pub path: String,
    pub label: String,
    pub kind: ChangeNodeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<DiffStatus>,
    pub additions: u32,
    pub deletions: u32,
    pub files: u32,
    pub children: Vec<ChangeTreeNode>,
}

/// Intermediate representation: one node per real path segment. It is never serialized. A segment
/// may be both a file and a directory (a file→directory transition), hence `files` is a list.
#[derive(Default)]
struct RawNode {
    path: String,
    children: BTreeMap<String, RawNode>,
    files: Vec<FileDiff>,
}

fn insert(root: &mut RawNode, file: &FileDiff) {
    let segments: Vec<&str> = file
        .path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if segments.is_empty() {
        return;
    }
    let mut node = root;
    for (index, segment) in segments.iter().enumerate() {
        let entry = node
            .children
            .entry((*segment).to_string())
            .or_insert_with(|| RawNode {
                path: segments[..=index].join("/"),
                children: BTreeMap::new(),
                files: Vec::new(),
            });
        if index == segments.len() - 1 {
            entry.files.push(file.clone());
        }
        node = entry;
    }
}

/// Folders first, then files, both alphabetically. The flat list keeps its own server order.
fn shaped(children: BTreeMap<String, RawNode>) -> Vec<ChangeTreeNode> {
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for (name, child) in children {
        let node = convert(name, child);
        if node.kind == ChangeNodeKind::Folder {
            folders.push(node);
        } else {
            files.push(node);
        }
    }
    folders.extend(files);
    folders
}

/// Duplicate paths are possible in one diff (e.g. across repos): keep them as one row, with summed
/// counts and the first status, so keys stay unique and no change is lost.
fn file_node(name: String, path: String, files: &[FileDiff]) -> ChangeTreeNode {
    let first = &files[0];
    ChangeTreeNode {
        path,
        label: name,
        kind: ChangeNodeKind::File,
        status: Some(first.status),
        additions: files.iter().map(|file| file.additions).sum(),
        deletions: files.iter().map(|file| file.deletions).sum(),
        files: files.len() as u32,
        children: Vec::new(),
    }
}

fn convert(name: String, raw: RawNode) -> ChangeTreeNode {
    let children = shaped(raw.children);
    if children.is_empty() && !raw.files.is_empty() {
        return file_node(name, raw.path, &raw.files);
    }
    let path = raw.path;
    let mut all = children;
    if !raw.files.is_empty() {
        all.push(file_node(name.clone(), path.clone(), &raw.files));
    }
    let mut node = ChangeTreeNode {
        path,
        label: format!("{name}/"),
        kind: ChangeNodeKind::Folder,
        status: None,
        additions: all.iter().map(|child| child.additions).sum(),
        deletions: all.iter().map(|child| child.deletions).sum(),
        files: all.iter().map(|child| child.files).sum(),
        children: all,
    };
    collapse(&mut node);
    node
}

/// A folder with a single child folder is one row, recursively (`src/a/b/`), never a chain of
/// one-item Expand buttons. Folders with no changed file below them cannot exist: input is files.
fn collapse(node: &mut ChangeTreeNode) {
    while node.kind == ChangeNodeKind::Folder
        && node.children.len() == 1
        && node.children[0].kind == ChangeNodeKind::Folder
    {
        let child = node.children.remove(0);
        node.label.push_str(&child.label);
        node.path = child.path;
        node.children = child.children;
    }
}

/// Shapes the flat diff list into the rows rendered by the Changes tree. Empty input is empty.
pub fn shape_change_tree(files: &[FileDiff]) -> Vec<ChangeTreeNode> {
    let mut root = RawNode::default();
    for file in files {
        insert(&mut root, file);
    }
    shaped(root.children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::DiffLineKind;

    const FIXTURE: &str = include_str!("../../../fixtures/contracts/change-tree.json");

    fn file(path: &str, status: DiffStatus, additions: u32, deletions: u32) -> FileDiff {
        FileDiff {
            path: path.to_string(),
            status,
            additions,
            deletions,
            lines: vec![crate::diff::DiffLine {
                kind: DiffLineKind::Ctx,
                old: None,
                new: None,
                text: String::new(),
            }],
        }
    }

    #[test]
    fn empty_input_has_no_rows() {
        assert!(shape_change_tree(&[]).is_empty());
    }

    #[test]
    fn single_child_folder_chains_collapse_into_one_row() {
        let files = [
            file("repo/src/a/b/one.ts", DiffStatus::Modified, 3, 1),
            file("repo/src/a/b/two.ts", DiffStatus::Added, 2, 0),
        ];
        let tree = shape_change_tree(&files);
        assert_eq!(tree.len(), 1);
        let folder = &tree[0];
        assert_eq!(folder.kind, ChangeNodeKind::Folder);
        assert_eq!(folder.label, "repo/src/a/b/");
        assert_eq!(folder.path, "repo/src/a/b");
        assert_eq!(
            (folder.additions, folder.deletions, folder.files),
            (5, 1, 2)
        );
        assert_eq!(folder.children.len(), 2);
        assert_eq!(folder.children[0].label, "one.ts");
        assert_eq!(folder.children[1].path, "repo/src/a/b/two.ts");
    }

    #[test]
    fn branching_folders_keep_only_the_levels_that_matter() {
        let files = [
            file("src/a/x.ts", DiffStatus::Modified, 1, 2),
            file("src/a/b/y.ts", DiffStatus::Deleted, 0, 4),
            file("src/c/z.ts", DiffStatus::Added, 6, 0),
        ];
        let tree = shape_change_tree(&files);
        assert_eq!(tree.len(), 1);
        let src = &tree[0];
        assert_eq!(src.label, "src/");
        assert_eq!(src.files, 3);
        let a = &src.children[0];
        assert_eq!(a.label, "a/");
        assert_eq!(a.children[0].label, "b/");
        assert_eq!(a.children[0].children[0].label, "y.ts");
        assert_eq!(a.children[1].label, "x.ts");
        assert_eq!(src.children[1].label, "c/");
        assert_eq!(src.children[1].children[0].label, "z.ts");
    }

    #[test]
    fn root_files_are_rows_without_a_folder() {
        let tree = shape_change_tree(&[file("README.md", DiffStatus::Modified, 1, 1)]);
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].kind, ChangeNodeKind::File);
        assert_eq!(tree[0].label, "README.md");
        assert_eq!(tree[0].status, Some(DiffStatus::Modified));
    }

    #[test]
    fn a_path_that_is_both_file_and_folder_keeps_both_rows() {
        let files = [
            file("a/foo", DiffStatus::Modified, 2, 0),
            file("a/foo/bar.ts", DiffStatus::Added, 5, 1),
        ];
        let tree = shape_change_tree(&files);
        let folder = &tree[0];
        assert_eq!(folder.label, "a/foo/");
        assert_eq!(folder.files, 2);
        assert_eq!(folder.children.len(), 2);
        assert_eq!(folder.children[0].label, "bar.ts");
        assert_eq!(folder.children[1].label, "foo");
        assert_eq!(folder.children[1].kind, ChangeNodeKind::File);
        assert_eq!(
            (folder.children[1].additions, folder.children[1].deletions),
            (2, 0)
        );

        let reversed = shape_change_tree(&files.into_iter().rev().collect::<Vec<_>>());
        assert_eq!(reversed, tree, "order of diffs never changes the shape");
    }

    #[test]
    fn duplicate_paths_are_counted_once_with_summed_counts() {
        let files = [
            file("src/a.rs", DiffStatus::Modified, 1, 1),
            file("src/a.rs", DiffStatus::Added, 2, 0),
        ];
        let tree = shape_change_tree(&files);
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].children.len(), 1);
        let row = &tree[0].children[0];
        assert_eq!(row.label, "a.rs");
        assert_eq!(row.files, 2);
        assert_eq!((row.additions, row.deletions), (3, 1));
    }

    #[test]
    fn shared_fixture_matches_the_rust_tree() {
        let files = [
            file("repo/src/a/b/one.ts", DiffStatus::Modified, 3, 1),
            file("repo/src/a/b/two.ts", DiffStatus::Added, 2, 0),
        ];
        let expected: Vec<ChangeTreeNode> =
            serde_json::from_str(FIXTURE).expect("change tree fixture");
        assert_eq!(shape_change_tree(&files), expected);
    }
}
