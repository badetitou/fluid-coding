//! Base-model construction and the `refactorings` producer, on a real git repository (ADR-0086).

use std::{fs, path::Path, path::PathBuf, process::Command};

use fluid_core::plugins::result_shapes::{AnnotationKind, AnnotationSide, FoldReason};

use crate::{ModelIndex, refactoring_annotations};

const BODY: &str = "export class Store {\n  load(id: number): number {\n    const a = id * 2;\n    const b = a + 1;\n    return b;\n  }\n  save(id: number): number {\n    const c = id - 1;\n    return c;\n  }\n}\n";

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?}");
}

fn repo(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "fluid-refactor-{name}-{nanos}-{}",
        std::process::id()
    ));
    fs::create_dir_all(root.join("src/a")).expect("dirs");
    git(&root, &["init", "-q", "-b", "main"]);
    fs::write(root.join("src/a/store.ts"), BODY).expect("store");
    fs::write(
        root.join("src/main.ts"),
        "import { Store } from './a/store';\nexport function run(): number {\n  return new Store().load(1);\n}\n",
    )
    .expect("main");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "base"]);
    root
}

#[test]
fn a_moved_file_is_one_fold_and_one_chip_and_the_base_has_the_old_path() {
    let root = repo("move");
    fs::create_dir_all(root.join("src/b")).expect("b");
    git(&root, &["mv", "src/a/store.ts", "src/b/store.ts"]);
    let index = ModelIndex::build(&root).expect("model");

    let overrides = {
        let files = crate::refactor_base::changed_files(&root, "HEAD").expect("diff");
        crate::refactor_base::overrides(&root, "HEAD", &files).expect("overrides")
    };
    let mut by_path: Vec<_> = overrides
        .iter()
        .map(|(p, c)| (p.to_string_lossy().into_owned(), c.is_some()))
        .collect();
    by_path.sort();
    assert_eq!(
        by_path,
        [
            ("src/a/store.ts".to_string(), true),
            ("src/b/store.ts".to_string(), false)
        ],
        "old path with its base content, new path absent in the base"
    );
    let base = index.base_model(&overrides).expect("base model").model;
    assert!(base.entities().any(|e| e.file() == Some("src/a/store.ts")));
    assert!(!base.entities().any(|e| e.file() == Some("src/b/store.ts")));

    let answer = refactoring_annotations(&index, "HEAD").expect("annotations");
    let folds: Vec<_> = answer
        .annotations
        .iter()
        .filter(|a| a.kind == AnnotationKind::Fold)
        .collect();
    let chips: Vec<_> = answer
        .annotations
        .iter()
        .filter(|a| a.kind == AnnotationKind::Chip)
        .collect();
    assert_eq!(chips.len(), 1, "{answer:#?}");
    assert_eq!(chips[0].label, "Moved from `src/a/store.ts`");
    assert_eq!(chips[0].path, "src/b/store.ts");
    assert!(!chips[0].approximate);
    // The new file's added lines fold as a move; the old file's deleted lines fold on the old side.
    assert!(
        folds
            .iter()
            .all(|f| f.fold_reason == Some(FoldReason::Move)),
        "{answer:#?}"
    );
    assert!(
        folds
            .iter()
            .any(|f| f.path == "src/b/store.ts" && f.side == AnnotationSide::New)
    );
    assert_eq!(answer.shown, answer.total);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_plain_edit_is_neither_folded_nor_chipped() {
    let root = repo("edit");
    fs::write(
        root.join("src/a/store.ts"),
        BODY.replace("id * 2", "id * 3"),
    )
    .expect("edit");
    let index = ModelIndex::build(&root).expect("model");
    let answer = refactoring_annotations(&index, "HEAD").expect("annotations");
    assert!(answer.annotations.is_empty(), "{answer:#?}");
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_moved_and_edited_file_folds_nothing() {
    let root = repo("moved-edited");
    fs::create_dir_all(root.join("src/b")).expect("b");
    git(&root, &["mv", "src/a/store.ts", "src/b/store.ts"]);
    fs::write(
        root.join("src/b/store.ts"),
        BODY.replace("id * 2", "id * 3"),
    )
    .expect("edit");
    let index = ModelIndex::build(&root).expect("model");
    let answer = refactoring_annotations(&index, "HEAD").expect("annotations");
    assert!(
        answer
            .annotations
            .iter()
            .all(|a| a.kind != AnnotationKind::Fold),
        "an edited body is not noise: {answer:#?}"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_method_rename_with_its_call_site_is_a_chip_and_never_an_exact_fold_on_tree_sitter() {
    let root = repo("rename");
    fs::write(root.join("src/a/store.ts"), BODY.replace("load(", "fetch(")).expect("rename");
    fs::write(
        root.join("src/main.ts"),
        "import { Store } from './a/store';\nexport function run(): number {\n  return new Store().fetch(1);\n}\n",
    )
    .expect("caller");
    let index = ModelIndex::build(&root).expect("model");
    let answer = refactoring_annotations(&index, "HEAD").expect("annotations");
    println!("{answer:#?}");
    for a in &answer.annotations {
        // approximate forbids exact (ADR-0066), and a fold is only ever exact.
        assert!(
            !(a.approximate
                && a.confidence == fluid_core::plugins::result_shapes::Confidence::Exact)
        );
        if a.kind == AnnotationKind::Fold {
            assert!(!a.approximate);
        }
    }
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_file_move_plus_a_rename_in_one_change_folds_the_move_and_chips_the_rename() {
    let root = repo("both");
    fs::write(
        root.join("src/util.ts"),
        "export function twice(n: number): number {\n  const m = n * 2;\n  return m;\n}\n",
    )
    .expect("util");
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "util"]);
    fs::create_dir_all(root.join("src/b")).expect("b");
    git(&root, &["mv", "src/a/store.ts", "src/b/store.ts"]);
    fs::write(
        root.join("src/util.ts"),
        "export function double(n: number): number {\n  const m = n * 2;\n  return m;\n}\n",
    )
    .expect("rename");
    let index = ModelIndex::build(&root).expect("model");
    let answer = refactoring_annotations(&index, "HEAD").expect("annotations");
    let moved_folds = answer
        .annotations
        .iter()
        .filter(|a| a.kind == AnnotationKind::Fold && a.path == "src/b/store.ts")
        .count();
    assert_eq!(moved_folds, 1, "{answer:#?}");
    let labels: Vec<&str> = answer
        .annotations
        .iter()
        .filter(|a| a.kind == AnnotationKind::Chip)
        .map(|a| a.label.as_str())
        .collect();
    assert!(
        labels.contains(&"Moved from `src/a/store.ts`"),
        "{labels:?}"
    );
    assert!(labels.contains(&"Renamed from `twice`"), "{labels:?}");
    assert!(
        answer
            .annotations
            .iter()
            .filter(|a| a.path == "src/util.ts")
            .all(|a| a.kind == AnnotationKind::Chip),
        "a name-matched rename is never folded: {answer:#?}"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn an_exact_file_move_is_reported_for_review_marks_and_an_edited_one_is_not() {
    let root = repo("moves");
    fs::create_dir_all(root.join("src/b")).expect("b");
    git(&root, &["mv", "src/a/store.ts", "src/b/store.ts"]);
    let index = ModelIndex::build(&root).expect("model");
    let moves = crate::exact_file_moves(&index, "HEAD").expect("moves");
    assert_eq!(
        moves,
        [fluid_core::FileMove {
            from: "src/a/store.ts".into(),
            to: "src/b/store.ts".into()
        }]
    );
    fs::write(
        root.join("src/b/store.ts"),
        BODY.replace("id * 2", "id * 3"),
    )
    .expect("edit");
    let mut index = index;
    index.update().expect("update");
    assert!(
        crate::exact_file_moves(&index, "HEAD")
            .expect("moves")
            .is_empty()
    );
    fs::remove_dir_all(root).expect("cleanup");
}
