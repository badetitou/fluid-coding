use std::{fs, path::Path, path::PathBuf, process::Command};

use super::ChangedFile;
use crate::{ScratchWorktree, scratch_root};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn repo() -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("fluid-audit-{}-{seq}", std::process::id()));
    fs::create_dir_all(&dir).expect("dir");
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\n").expect("a");
    fs::write(dir.join(".gitignore"), "tests/*_ignored.sh\n").expect("ignore");
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    dir
}

fn worktree(repo: &Path) -> ScratchWorktree {
    ScratchWorktree::add(repo, &scratch_root(repo).join("run-0").join("w"), "main").expect("add")
}

#[test]
fn changed_files_name_new_edited_and_ignored_files() {
    let repo = repo();
    let wt = worktree(&repo);
    fs::write(wt.path().join("a.txt"), "two\n").expect("edit");
    fs::create_dir_all(wt.path().join("tests")).expect("dir");
    fs::write(wt.path().join("tests/new_test.sh"), "true\n").expect("new");
    fs::write(wt.path().join("tests/x_ignored.sh"), "true\n").expect("ignored");
    let mut changed = wt.reader().changed_files().expect("status");
    changed.sort_by(|a, b| a.path.cmp(&b.path));
    let file = |path: &str, tracked, ignored| ChangedFile {
        path: path.into(),
        tracked,
        ignored,
    };
    assert_eq!(
        changed,
        vec![
            file("a.txt", true, false),
            file("tests/new_test.sh", false, false),
            file("tests/x_ignored.sh", false, true),
        ]
    );
    drop(wt);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn a_rewritten_dot_git_file_does_not_redirect_the_reads() {
    let repo = repo();
    let wt = worktree(&repo);
    fs::write(wt.path().join(".git"), "gitdir: /nonexistent/elsewhere\n").expect("tamper");
    fs::write(wt.path().join("new_test.sh"), "true\n").expect("new");
    let changed = wt
        .reader()
        .changed_files()
        .expect("pinned to the recorded admin dir");
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].path, "new_test.sh");
    let reason = wt
        .reader()
        .audit(&["new_test.sh".into()])
        .expect("audit")
        .expect("refused");
    assert!(reason.contains(".git file"), "{reason}");
    drop(wt);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn a_clean_worktree_with_only_accepted_files_passes_the_audit() {
    let repo = repo();
    let wt = worktree(&repo);
    fs::write(wt.path().join("new_test.sh"), "true\n").expect("new");
    assert_eq!(
        wt.reader().audit(&["new_test.sh".into()]).expect("audit"),
        None
    );
    let extra = wt
        .reader()
        .audit(&[])
        .expect("audit")
        .expect("an unlisted file is an extra");
    assert!(extra.contains("new_test.sh"), "{extra}");
    drop(wt);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn files_inside_a_submodule_directory_are_found_by_the_walk() {
    let repo = repo();
    let sha = git(&repo, &["rev-parse", "HEAD"]);
    git(
        &repo,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{sha},sub"),
        ],
    );
    git(&repo, &["commit", "-q", "-m", "gitlink"]);
    let wt = worktree(&repo);
    fs::create_dir_all(wt.path().join("sub")).expect("sub");
    fs::write(wt.path().join("sub/evil_test.sh"), "true\n").expect("hidden");
    assert!(
        wt.reader().changed_files().expect("status").is_empty(),
        "git status does not see it"
    );
    let found = wt
        .reader()
        .audit(&[])
        .expect("audit")
        .expect("the walk does");
    assert!(found.contains("sub/evil_test.sh"), "{found}");
    drop(wt);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[test]
fn skip_worktree_entries_refuse_the_attempt() {
    let repo = repo();
    let wt = worktree(&repo);
    git(wt.path(), &["update-index", "--skip-worktree", "a.txt"]);
    fs::write(wt.path().join("a.txt"), "hidden edit\n").expect("edit");
    assert!(
        wt.reader().changed_files().expect("status").is_empty(),
        "git status hides it"
    );
    let reason = wt.reader().audit(&[]).expect("audit").expect("refused");
    assert!(reason.contains("skip-worktree"), "{reason}");
    drop(wt);
    fs::remove_dir_all(repo).expect("cleanup");
}

#[cfg(unix)]
#[test]
fn an_unreadable_directory_is_an_extra_not_an_empty_one() {
    use std::os::unix::fs::PermissionsExt;
    let repo = repo();
    let wt = worktree(&repo);
    let locked = wt.path().join("locked");
    fs::create_dir_all(&locked).expect("dir");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    let found = wt.reader().audit(&[]).expect("audit");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("restore");
    // A process that ignores permissions (root) can read it; then there is simply nothing in it.
    if let Some(reason) = found {
        assert!(reason.contains("unreadable"), "{reason}");
    }
    drop(wt);
    fs::remove_dir_all(repo).expect("cleanup");
}
