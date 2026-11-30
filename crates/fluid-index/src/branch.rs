//! Create or switch to a task's branch in the active repo. This is the only git write in the
//! read-only index layer, so it refuses to run over uncommitted work instead of carrying it along.

use std::{path::Path, process::Command};

use fluid_core::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchStart {
    pub branch: String,
    /// True when the branch did not exist and was created from the current HEAD.
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchStartError {
    InvalidName(String),
    Dirty,
    NoActiveRepo,
    Git(String),
}

impl std::fmt::Display for BranchStartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidName(name) => write!(formatter, "`{name}` is not a valid branch name"),
            Self::Dirty => write!(
                formatter,
                "the working tree has uncommitted changes; commit or stash them before starting a task"
            ),
            Self::NoActiveRepo => write!(formatter, "no active repo to create the branch in"),
            Self::Git(message) => write!(formatter, "git failed: {message}"),
        }
    }
}

pub fn start_branch(project: &Project, branch: &str) -> Result<BranchStart, BranchStartError> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .ok_or(BranchStartError::NoActiveRepo)?;
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let valid = git(&dir, &["check-ref-format", "--branch", branch])
        .map(|output| output.status.success())
        .unwrap_or(false);
    if !valid {
        return Err(BranchStartError::InvalidName(branch.to_string()));
    }
    // Untracked files do not block: git refuses to overwrite them, and project files are often untracked.
    let status = git(&dir, &["status", "--porcelain", "--untracked-files=no"])?;
    if !status.stdout.is_empty() {
        return Err(BranchStartError::Dirty);
    }
    let exists = git(
        &dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?
    .status
    .success();
    let args: Vec<&str> = if exists {
        vec!["switch", branch]
    } else {
        vec!["switch", "-c", branch]
    };
    let output = git(&dir, &args)?;
    if !output.status.success() {
        return Err(BranchStartError::Git(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    Ok(BranchStart {
        branch: branch.to_string(),
        created: !exists,
    })
}

struct GitOutput {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn git(dir: &Path, args: &[&str]) -> Result<GitOutput, BranchStartError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|error| BranchStartError::Git(error.to_string()))?;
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
    use std::fs;

    fn temp_repo(tag: &str) -> (std::path::PathBuf, Project) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fluid-branch-{tag}-{nanos}"));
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

    fn current(dir: &std::path::Path) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .output()
            .expect("git");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    #[test]
    fn creates_the_branch_from_head_when_it_is_missing() {
        let (dir, project) = temp_repo("create");
        let start = start_branch(&project, "12-add-task").expect("branch");
        assert_eq!(
            start,
            BranchStart {
                branch: "12-add-task".into(),
                created: true
            }
        );
        assert_eq!(current(&dir), "12-add-task");
    }

    #[test]
    fn switches_to_an_existing_branch_without_recreating_it() {
        let (dir, project) = temp_repo("switch");
        start_branch(&project, "feature").expect("create");
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["switch", "-q", "main"])
            .status()
            .expect("git");
        let start = start_branch(&project, "feature").expect("switch");
        assert!(!start.created);
        assert_eq!(current(&dir), "feature");
    }

    #[test]
    fn refuses_to_run_over_uncommitted_changes() {
        let (dir, project) = temp_repo("dirty");
        fs::write(dir.join("a.txt"), "two\n").expect("write");
        assert_eq!(start_branch(&project, "next"), Err(BranchStartError::Dirty));
        assert_eq!(current(&dir), "main");
    }

    #[test]
    fn rejects_names_git_would_refuse() {
        let (_dir, project) = temp_repo("name");
        assert_eq!(
            start_branch(&project, "bad..name"),
            Err(BranchStartError::InvalidName("bad..name".into()))
        );
    }
}
