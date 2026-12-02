//! Writing local issues to `.claude/issues/<n>-<slug>.md` (ADR-0032). The files are the source of
//! truth: numbers come from the directory, never from a counter, and every write is a temp file in
//! the same directory, `fsync`, then `rename`, so a crash leaves either the old or the new file.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use fluid_core::{Project, Repo, Task, branch_name, parse_local_issue, serialize_local_preserving};

use super::tasks::{CHAT_FOLDER, ISSUES_FOLDER};

#[derive(Debug, thiserror::Error)]
pub enum TaskWriteError {
    #[error("local tasks are disabled for this project")]
    Disabled,
    #[error("the project has no repository to hold `.claude/issues`")]
    NoRepo,
    #[error("only local tasks have issue files")]
    NotLocal,
    #[error("no readable issue file holds `{0}`; it may have been moved or deleted")]
    NotFound(String),
    #[error("the next local issue number does not fit in 64 bits")]
    NumberOverflow,
    #[error("invalid local issue path: {0}")]
    InvalidPath(String),
    #[error("cannot read local issues in `{path}`: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot write local issue `{path}`: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

fn sorted_repos(project: &Project) -> Vec<&Repo> {
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    repos
}

/// A task folder of a repo: local issues or the chat tasks.
fn repo_folder(project: &Project, repo: &Repo, folder: &str) -> PathBuf {
    Path::new(&project.workspace_root)
        .join(repo.local_path().unwrap_or("."))
        .join(folder)
}

fn md_files(dir: &Path) -> Result<Vec<PathBuf>, TaskWriteError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(TaskWriteError::Read {
                path: dir.display().to_string(),
                source,
            });
        }
    };
    let mut files = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| !name.to_string_lossy().starts_with('.'))
        })
        .collect::<Vec<_>>();
    files.sort();
    Ok(files)
}

/// Number claimed by a file: its `<n>-` name prefix or its `id:` key, whichever is larger. Files
/// that fail to parse still count, so a broken issue never has its number reused.
fn claimed_number(path: &Path) -> u64 {
    let from_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .and_then(|name| name.split('-').next().and_then(|n| n.parse::<u64>().ok()))
        .unwrap_or(0);
    let from_id = fs::read_to_string(path)
        .ok()
        .and_then(|text| id_of(&text))
        .unwrap_or(0);
    from_name.max(from_id)
}

fn id_of(text: &str) -> Option<u64> {
    let rest = text.trim_start().strip_prefix("---\n")?;
    let (head, _) = rest.split_once("\n---")?;
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.trim() == "id")
        .and_then(|(_, value)| value.trim().parse().ok())
}

/// `max(number in every repo's .claude/issues) + 1`, read from disk now.
pub fn next_local_number(project: &Project) -> Result<u64, TaskWriteError> {
    let mut max = 0;
    for repo in sorted_repos(project) {
        for folder in [ISSUES_FOLDER, CHAT_FOLDER] {
            for file in md_files(&repo_folder(project, repo, folder))? {
                max = max.max(claimed_number(&file));
            }
        }
    }
    max.checked_add(1).ok_or(TaskWriteError::NumberOverflow)
}

/// Creates the next local issue in the primary repo (first by key), creating `.claude/issues` on
/// first use. `make` receives the number claimed from disk and returns the task to persist.
pub fn create_local_task(
    project: &Project,
    make: impl FnOnce(u64) -> Task,
) -> Result<Task, TaskWriteError> {
    if !super::tasks::local_enabled(project) {
        return Err(TaskWriteError::Disabled);
    }
    let repo = *sorted_repos(project)
        .first()
        .ok_or(TaskWriteError::NoRepo)?;
    let task = make(next_local_number(project)?);
    let name = format!("{}.md", branch_name(&task));
    let target = scoped(project, repo, ISSUES_FOLDER, &name)?;
    atomic_write(&target, &serialize_local_preserving(&task, None))?;
    Ok(task)
}

/// Creates the task of an agent chat in the primary repo's `.fluid/tasks`. Unlike a local issue it is
/// allowed when local tasks are off: the chat still needs a task to own its worktree and its request.
pub fn create_chat_task(
    project: &Project,
    make: impl FnOnce(u64) -> Task,
) -> Result<Task, TaskWriteError> {
    let repo = *sorted_repos(project)
        .first()
        .ok_or(TaskWriteError::NoRepo)?;
    let task = make(next_local_number(project)?);
    let name = format!("{}.md", branch_name(&task));
    let target = scoped(project, repo, CHAT_FOLDER, &name)?;
    atomic_write(&target, &serialize_local_preserving(&task, None))?;
    Ok(task)
}

/// Re-reads the issue file holding local task `number` from disk, applies `change` to what is
/// there now (so edits made by `board.py` or an agent since the last load survive), and writes it
/// back keeping unknown keys and the original status token. A missing or unparsable file is
/// [`TaskWriteError::NotFound`]; nothing is created.
pub fn update_local_task(
    project: &Project,
    number: u64,
    change: impl FnOnce(&mut Task),
) -> Result<Task, TaskWriteError> {
    for repo in sorted_repos(project) {
        for file in md_files(&repo_folder(project, repo, ISSUES_FOLDER))?
            .into_iter()
            .chain(md_files(&repo_folder(project, repo, CHAT_FOLDER))?)
        {
            let Ok(existing) = fs::read_to_string(&file) else {
                continue;
            };
            let Ok(issue) = parse_local_issue(&existing) else {
                continue;
            };
            if issue.task.number != Some(number) {
                continue;
            }
            let mut task = issue.task;
            change(&mut task);
            atomic_write(&file, &serialize_local_preserving(&task, Some(&existing)))?;
            return Ok(task);
        }
    }
    Err(TaskWriteError::NotFound(fluid_core::local_key(number)))
}

fn scoped(
    project: &Project,
    repo: &Repo,
    folder: &str,
    name: &str,
) -> Result<PathBuf, TaskWriteError> {
    project
        .scope_path(&repo.key, &format!("{folder}/{name}"))
        .map(|scoped| scoped.absolute_path)
        .map_err(|error| TaskWriteError::InvalidPath(error.to_string()))
}

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn atomic_write(target: &Path, text: &str) -> Result<(), TaskWriteError> {
    let write_error = |source| TaskWriteError::Write {
        path: target.display().to_string(),
        source,
    };
    let dir = target.parent().ok_or_else(|| {
        TaskWriteError::InvalidPath(format!("`{}` has no parent directory", target.display()))
    })?;
    let created = !dir.exists();
    fs::create_dir_all(dir).map_err(write_error)?;
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Unique per process and per call, so concurrent writers never share a temp file.
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let result = (|| {
        let mut file = File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, target)
    })();
    if let Err(source) = result {
        let _ = fs::remove_file(&temp);
        return Err(write_error(source));
    }
    // Best effort: persist the rename, and the new directory entry when we created `dir`.
    sync_dir(dir);
    if created {
        if let Some(parent) = dir.parent() {
            sync_dir(parent);
        }
    }
    Ok(())
}

fn sync_dir(dir: &Path) {
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
}

#[cfg(test)]
#[path = "task_files_tests.rs"]
mod tests;
