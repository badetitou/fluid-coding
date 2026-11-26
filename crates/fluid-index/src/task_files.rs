//! Writing local issues to `.claude/issues/<n>-<slug>.md` (ADR-0032). The files are the source of
//! truth: numbers come from the directory, never from a counter, and every write is a temp file in
//! the same directory, `fsync`, then `rename`, so a crash leaves either the old or the new file.

use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

use fluid_core::{
    Project, Repo, Task, TaskSource, branch_name, parse_local_issue, serialize_local_preserving,
};

#[derive(Debug, thiserror::Error)]
pub enum TaskWriteError {
    #[error("local tasks are disabled for this project")]
    Disabled,
    #[error("the project has no repository to hold `.claude/issues`")]
    NoRepo,
    #[error("only local tasks have issue files")]
    NotLocal,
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

fn issues_dir(project: &Project, repo: &Repo) -> PathBuf {
    Path::new(&project.workspace_root)
        .join(&repo.path)
        .join(".claude")
        .join("issues")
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
        for file in md_files(&issues_dir(project, repo))? {
            max = max.max(claimed_number(&file));
        }
    }
    Ok(max + 1)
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
    let target = scoped(project, repo, &name)?;
    atomic_write(&target, &serialize_local_preserving(&task, None))?;
    Ok(task)
}

/// Persists a changed local task into the file that holds it, keeping unknown frontmatter keys
/// and the original status token. A task without a file yet is written to the primary repo.
pub fn save_local_task(project: &Project, task: &Task) -> Result<(), TaskWriteError> {
    if task.source != TaskSource::Local {
        return Err(TaskWriteError::NotLocal);
    }
    let Some(number) = task.number else {
        return Err(TaskWriteError::NotLocal);
    };
    for repo in sorted_repos(project) {
        for file in md_files(&issues_dir(project, repo))? {
            let Ok(existing) = fs::read_to_string(&file) else {
                continue;
            };
            let holds =
                parse_local_issue(&existing).is_ok_and(|issue| issue.task.number == Some(number));
            if holds {
                return atomic_write(&file, &serialize_local_preserving(task, Some(&existing)));
            }
        }
    }
    let repo = *sorted_repos(project)
        .first()
        .ok_or(TaskWriteError::NoRepo)?;
    let target = scoped(project, repo, &format!("{}.md", branch_name(task)))?;
    atomic_write(&target, &serialize_local_preserving(task, None))
}

fn scoped(project: &Project, repo: &Repo, name: &str) -> Result<PathBuf, TaskWriteError> {
    project
        .scope_path(&repo.key, &format!(".claude/issues/{name}"))
        .map(|scoped| scoped.absolute_path)
        .map_err(|error| TaskWriteError::InvalidPath(error.to_string()))
}

fn atomic_write(target: &Path, text: &str) -> Result<(), TaskWriteError> {
    let write_error = |source| TaskWriteError::Write {
        path: target.display().to_string(),
        source,
    };
    let dir = target.parent().ok_or_else(|| {
        TaskWriteError::InvalidPath(format!("`{}` has no parent directory", target.display()))
    })?;
    fs::create_dir_all(dir).map_err(write_error)?;
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.tmp"));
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
    // Best effort: persist the rename itself. Not every platform can fsync a directory.
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
    Ok(())
}

#[cfg(test)]
#[path = "task_files_tests.rs"]
mod tests;
