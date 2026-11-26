//! One git worktree per task. Starting work never checks out the task branch in the main checkout:
//! uncommitted work stays where it is and the agent runs in its own directory.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use fluid_core::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskWorktree {
    pub branch: String,
    /// Absolute path used as the agent's working directory.
    pub path: PathBuf,
    /// True when the branch did not exist and was created from HEAD.
    pub created: bool,
    /// True when an existing worktree for the same branch was reused.
    pub reused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeStartError {
    InvalidName(String),
    NoActiveRepo,
    Io(String),
    Git(String),
}

impl std::fmt::Display for WorktreeStartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "`{name}` is not a valid branch name"),
            Self::NoActiveRepo => write!(formatter, "no active repo to create the worktree in"),
            Self::Io(message) => write!(formatter, "filesystem error: {message}"),
            Self::Git(message) => write!(formatter, "git failed: {message}"),
        }
    }
}

/// Path of the task's worktree when it already exists on disk. Read-only: nothing is created, so
/// aggregate endpoints can ask without side effects.
pub fn existing_task_worktree(project: &Project, key: &str) -> Option<PathBuf> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)?;
    let workspace = canonicalize(&Path::new(&project.workspace_root).join(&repo.path)).ok()?;
    let path = workspace
        .join(".fluid-coding")
        .join("worktrees")
        .join(worktree_name(key));
    path.is_dir().then_some(path)
}

/// Creates or reuses `.fluid-coding/worktrees/<sanitized-key>-<fingerprint>/` for the task's branch.
/// The task key is sanitised and fingerprinted so keys like `local:1` and
/// `github:owner/repo#1` cannot collide or escape the workspace.
pub fn start_task_worktree(
    project: &Project,
    key: &str,
    branch: &str,
) -> Result<TaskWorktree, WorktreeStartError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(WorktreeStartError::NoActiveRepo)?;
    let repo_dir = Path::new(&project.workspace_root).join(&repo.path);
    let valid = git(&repo_dir, &["check-ref-format", "--branch", branch])
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !valid {
        return Err(WorktreeStartError::InvalidName(branch.to_string()));
    }
    let workspace = canonicalize(&repo_dir)?;
    let path = workspace
        .join(".fluid-coding")
        .join("worktrees")
        .join(worktree_name(key));
    let branch_exists = git(
        &repo_dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?
    .status
    .success();
    if path.exists() {
        return reuse(&path, branch);
    }
    let parent = path
        .parent()
        .ok_or_else(|| WorktreeStartError::Io("worktree path has no parent".into()))?;
    fs::create_dir_all(parent).map_err(|error| WorktreeStartError::Io(error.to_string()))?;
    let path_arg = path.to_string_lossy().to_string();
    let args: Vec<&str> = if branch_exists {
        vec!["worktree", "add", "-q", &path_arg, branch]
    } else {
        vec!["worktree", "add", "-q", "-b", branch, &path_arg]
    };
    let output = git(&repo_dir, &args)?;
    if !output.status.success() {
        return Err(WorktreeStartError::Git(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(TaskWorktree {
        branch: branch.to_string(),
        path,
        created: !branch_exists,
        reused: false,
    })
}

fn reuse(path: &Path, branch: &str) -> Result<TaskWorktree, WorktreeStartError> {
    if !path.join(".git").exists() {
        return Err(WorktreeStartError::Git(format!(
            "`{}` already exists and is not a git worktree",
            path.display()
        )));
    }
    let output = git(path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let current = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || current != branch {
        return Err(WorktreeStartError::Git(format!(
            "worktree `{}` is on `{current}`, expected `{branch}`",
            path.display()
        )));
    }
    Ok(TaskWorktree {
        branch: branch.to_string(),
        path: path.to_path_buf(),
        created: false,
        reused: true,
    })
}

fn canonicalize(path: &Path) -> Result<PathBuf, WorktreeStartError> {
    fs::canonicalize(path).map_err(|error| WorktreeStartError::Io(error.to_string()))
}

fn worktree_name(key: &str) -> String {
    let stem: String = key
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
                byte as char
            } else {
                '-'
            }
        })
        .collect();
    let stem = stem.trim_matches('-');
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!(
        "{}-{hash:016x}",
        if stem.is_empty() { "task" } else { stem }
    )
}

struct GitOutput {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn git(dir: &Path, args: &[&str]) -> Result<GitOutput, WorktreeStartError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|error| WorktreeStartError::Git(error.to_string()))?;
    Ok(GitOutput {
        status: output.status,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{fs, time::SystemTime};

    fn temp_repo(tag: &str) -> (PathBuf, Project) {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fluid-worktree-{tag}-{nanos}"));
        fs::create_dir_all(&dir).expect("temp dir");
        let run = |args: &[&str]| {
            let status = Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .status()
                .expect("git");
            assert!(status.success(), "git {args:?} failed");
        };
        run(&["init", "-q", "-b", "main"]);
        fs::write(dir.join("a.txt"), "one\n").expect("write");
        run(&["add", "a.txt"]);
        run(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "-m",
            "init",
        ]);
        let project: Project = serde_json::from_value(json!({
            "id": "t",
            "name": "t",
            "workspaceRoot": dir.to_string_lossy(),
            "repos": [{ "key": "r", "path": "." }],
            "activeRepo": "r",
        }))
        .expect("project");
        (dir, project)
    }

    #[test]
    fn creates_a_worktree_without_touching_a_dirty_main_checkout() {
        let (dir, project) = temp_repo("create");
        fs::write(dir.join("a.txt"), "dirty\n").expect("write");
        let started = start_task_worktree(&project, "local:1", "1-work").expect("worktree");
        assert_eq!(started.branch, "1-work");
        assert!(started.created);
        assert!(!started.reused);
        assert!(started.path.join("a.txt").exists());
        let head = git(&started.path, &["rev-parse", "--abbrev-ref", "HEAD"]).expect("head");
        assert_eq!(String::from_utf8_lossy(&head.stdout).trim(), "1-work");
        let status = git(&dir, &["status", "--porcelain", "--untracked-files=no"]).expect("status");
        assert_eq!(String::from_utf8_lossy(&status.stdout), " M a.txt\n");
        assert_eq!(
            git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"])
                .expect("main head")
                .stdout,
            b"main\n"
        );
    }

    #[test]
    fn reuses_the_worktree_for_the_same_task() {
        let (_dir, project) = temp_repo("reuse");
        let first = start_task_worktree(&project, "local:2", "2-work").expect("first");
        let second = start_task_worktree(&project, "local:2", "2-work").expect("second");
        assert_eq!(first.path, second.path);
        assert!(second.reused);
        assert!(!second.created);
    }

    #[test]
    fn rejects_invalid_branch_names() {
        let (_dir, project) = temp_repo("name");
        assert_eq!(
            start_task_worktree(&project, "local:3", "bad..name"),
            Err(WorktreeStartError::InvalidName("bad..name".into()))
        );
    }

    #[test]
    fn rejects_a_missing_active_repo() {
        let dir = std::env::temp_dir().join(format!(
            "fluid-worktree-empty-{}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("temp dir");
        let project: Project = serde_json::from_value(json!({
            "id": "t", "name": "t", "workspaceRoot": dir, "repos": [], "activeRepo": "r",
        }))
        .expect("project");
        assert_eq!(
            start_task_worktree(&project, "local:4", "4-work"),
            Err(WorktreeStartError::NoActiveRepo)
        );
    }
}
