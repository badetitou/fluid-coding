use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use fluid_core::{Project, ProjectKind, ProjectSettings, Repo};

use super::{analyze_at, safe_ref};

const FIRST: &str = "package demo;

public class Loop {
  public void ping() {
    pong();
  }
  public void pong() {
    ping();
  }
}
";

const SECOND: &str = "package demo;

public class Loop {
  public void ping() {
    pong();
  }
  public void pong() {
    ping();
  }
  public void lonely() {
  }
}
";

fn git(root: &PathBuf, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Fluid",
            "-c",
            "user.email=fluid@example.test",
        ])
        .args(args)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn workspace() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("fluid-baseline-test-{nanos}-{unique}"));
    fs::create_dir_all(path.join("src")).expect("src");
    git(&path, &["init", "-q"]);
    fs::write(path.join("src/Loop.java"), FIRST).expect("first source");
    git(&path, &["add", "src/Loop.java"]);
    git(&path, &["commit", "-q", "-m", "first"]);
    path
}

fn project(root: &Path) -> Project {
    Project {
        version: 1,
        id: "baseline-fixture".into(),
        name: "Baseline fixture".into(),
        kind: ProjectKind::Local,
        pharo_config: None,
        workspace_root: root.to_string_lossy().into_owned(),
        repos: vec![Repo {
            key: "app".into(),
            path: Some(".".into()),
            remote_url: None,
            default_branch: Some("main".into()),
            languages: Vec::new(),
            trust: None,
            trusted: true,
        }],
        active_repo: "app".into(),
        settings: ProjectSettings::default(),
        relations: Vec::new(),
    }
}

#[test]
fn indexes_the_committed_tree_without_touching_the_checkout() {
    let root = workspace();
    fs::write(root.join("src/Loop.java"), SECOND).expect("working tree change");
    let project = project(&root);

    let baseline = analyze_at(&project, "HEAD").expect("baseline analysis");
    assert_eq!(baseline.reference, "HEAD");
    assert_eq!(baseline.commit.len(), 40);
    assert_eq!(baseline.analysis.cycles.len(), 1);
    assert_eq!(baseline.analysis.unused_count, 0);

    let live = super::analyze(&crate::load(&project).expect("live graph").graph);
    assert_eq!(
        live.unused_count, 1,
        "the working tree adds an isolated method"
    );
    assert_eq!(live.cycles.len(), baseline.analysis.cycles.len());

    assert_eq!(
        fs::read_to_string(root.join("src/Loop.java")).expect("checkout"),
        SECOND,
        "exporting a baseline must not restore the checkout"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn resolves_a_review_target_through_the_tracking_ref() {
    let root = workspace();
    let project = project(&root);
    git(&root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    fs::write(root.join("src/Loop.java"), SECOND).expect("newer commit");
    git(&root, &["add", "src/Loop.java"]);
    git(&root, &["commit", "-q", "-m", "second"]);

    let baseline = analyze_at(&project, "main").expect("origin/main baseline");
    assert_eq!(baseline.analysis.unused_count, 0);
    assert_ne!(baseline.commit, git_head(&root));
    fs::remove_dir_all(root).expect("cleanup");
}

fn git_head(root: &Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

#[test]
fn rejects_refs_that_could_be_git_options_or_path_tricks() {
    assert!(safe_ref("HEAD"));
    assert!(safe_ref("main"));
    assert!(safe_ref("origin/feature/analysis"));
    assert!(!safe_ref("-rf"));
    assert!(!safe_ref("../main"));
    assert!(!safe_ref("main..HEAD"));
    assert!(!safe_ref("main.lock"));

    let root = workspace();
    assert!(analyze_at(&project(&root), "--exec").is_err());
    fs::remove_dir_all(root).expect("cleanup");
}
