use std::{fs, path::PathBuf, time::Instant};

use crate::{ModelError, ModelIndex};

fn workspace(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("fluid-model-{name}-{nanos}-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("src/a.ts"),
        "export class Alpha {\n  run(): void { new Beta().go(); }\n}\nexport class Beta {\n  go(): void {}\n}\n",
    )
    .expect("a.ts");
    root
}

#[test]
fn builds_the_model_and_reports_a_ready_status() {
    let root = workspace("build");
    let index = ModelIndex::build(&root).expect("model");
    let status = index.status("model:1", None);
    assert_eq!(status.generation, "model:1");
    assert!(status.entities >= 2, "entities: {}", status.entities);
    assert!(
        status
            .languages
            .iter()
            .any(|language| language == "typescript")
    );
    let analysis = index.analyze("model:1").expect("analysis");
    assert_eq!(analysis.entities, status.entities);
    assert!(
        analysis
            .top_degrees
            .iter()
            .any(|row| row.entity.name == "Beta" || row.entity.name == "go")
    );
    assert!(
        !root.join("index.scip").exists(),
        "no indexer artefact in the checkout"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn update_is_a_no_op_until_a_file_changes() {
    let root = workspace("update");
    let mut index = ModelIndex::build(&root).expect("model");
    let before = index.status("g", None).entities;

    let idle = index.update().expect("idle update");
    assert!(!idle.rebuilt);
    assert_eq!(idle.files_changed, 0);

    fs::write(root.join("src/b.ts"), "export class Gamma {}\n").expect("b.ts");
    let update = index.update().expect("update");
    assert!(update.rebuilt);
    assert_eq!(update.files_changed, 1);
    assert!(index.status("g", None).entities > before);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_missing_root_is_a_typed_error() {
    let error = ModelIndex::build(&PathBuf::from("/definitely/not/here"))
        .err()
        .expect("error");
    assert!(matches!(error, ModelError::RootMissing { .. }));
    assert_eq!(error.code(), "model_root_missing");
}

#[test]
fn rust_is_modelled_and_the_fragment_cache_stays_out_of_the_tracked_tree() {
    let root = workspace("rust");
    fs::write(
        root.join("src/lib.rs"),
        "pub struct Gamma;\nimpl Gamma { pub fn go(&self) { self.go() } }\n",
    )
    .expect("lib.rs");
    let index = ModelIndex::build(&root).expect("model");
    let status = index.status("g", None);
    assert!(status.languages.iter().any(|l| l == "rust"), "{status:?}");
    assert!(root.join(".fluid-coding/cache/model").is_dir());
    let analysis = index.analyze("g").expect("analysis");
    assert!(analysis.cycles.components.is_empty());
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refresh_outside_git_falls_back_to_a_full_update() {
    let root = workspace("refresh");
    let mut index = ModelIndex::build(&root).expect("model");
    fs::write(root.join("src/b.ts"), "export class Gamma {}\n").expect("b.ts");
    let update = index.refresh().expect("refresh");
    assert!(update.rebuilt);
    assert_eq!(update.files_changed, 1);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn refresh_in_git_examines_only_the_dirty_paths() {
    let root = workspace("refresh-git");
    for args in [
        &["init", "-q"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "init",
        ],
    ] {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(args)
            .status()
            .expect("git")
            .success();
        assert!(ok, "git {args:?}");
    }
    let mut index = ModelIndex::build(&root).expect("model");
    fs::write(root.join("src/b.ts"), "export class Gamma {}\n").expect("b.ts");
    let update = index.refresh().expect("refresh");
    assert!(update.rebuilt);
    assert_eq!(update.files_changed, 1);
    fs::remove_file(root.join("src/b.ts")).expect("revert");
    let update = index.refresh().expect("refresh after revert");
    assert!(update.rebuilt, "a reverted file is still seen");
    fs::remove_dir_all(root).expect("cleanup");
}

/// Numbers for `docs/quality/performance.md`: `cargo test -p fluid-index --release measure -- --ignored --nocapture`.
#[test]
#[ignore = "measurement on the repository itself, run on demand"]
fn measure_on_this_repository() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let _ = fs::remove_dir_all(crate::model_index::fragment_cache_dir(&root));
    let started = Instant::now();
    let index = ModelIndex::build(&root).expect("model");
    let cold = started.elapsed();
    drop(index);
    let started = Instant::now();
    let mut index = ModelIndex::build(&root).expect("model");
    let warm = started.elapsed();
    let status = index.status("measure", None);
    let idle = index.update().expect("idle");
    let touched = root.join("crates/fluid-index/src/model_index.rs");
    let original = fs::read_to_string(&touched).expect("read");
    fs::write(&touched, format!("{original}\n// touch\n")).expect("touch");
    let update = index.refresh();
    fs::write(&touched, &original).expect("restore");
    let update = update.expect("update");
    fs::write(&touched, format!("{original}\n// touch2\n")).expect("touch");
    let full = index.update();
    fs::write(&touched, original).expect("restore");
    let full = full.expect("full update");
    let _ = index.refresh();
    let analysis_started = Instant::now();
    let analysis = index.analyze("measure").expect("analysis");
    println!(
        "build_cold={cold:?} build_warm_cache={warm:?} entities={} relations={} languages={:?} idle_update={:?} one_file_update_paths={:?} (files {}) one_file_full_update={:?} analysis={:?} cycles={} self_loops={} unused={}",
        status.entities,
        status.relations,
        status.languages,
        idle.elapsed,
        update.elapsed,
        update.files_changed,
        full.elapsed,
        analysis_started.elapsed(),
        analysis.cycles.count,
        analysis.cycles.self_loop_count,
        analysis.unused.total,
    );
}
