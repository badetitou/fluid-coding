//! Local tasks from real `.claude/issues/*.md` files, parsed by the pure core parser. Other task
//! providers remain snapshots supplied by upper layers; nothing is fetched here.

use std::{collections::BTreeSet, fs, path::Path};

use fluid_core::{Project, Task, TaskWarning, parse_local_issue};

pub(crate) fn load(project: &Project, warnings: &mut Vec<String>) -> Vec<Task> {
    let (tasks, found) = scan(project);
    warnings.extend(found.into_iter().map(|warning| warning.message));
    tasks
}

/// Local issues plus every problem found reading them. Unknown statuses load as `todo` with a
/// warning; nothing is dropped except unreadable, malformed or duplicate files.
pub fn load_local_tasks(project: &Project) -> (Vec<Task>, Vec<TaskWarning>) {
    scan(project)
}

/// Folder of local issues, relative to a repo. Written when local tasks are enabled.
pub(crate) const ISSUES_FOLDER: &str = ".claude/issues";
/// Folder of the tasks an agent chat creates. Read even when local tasks are off, so a chat keeps its
/// task on the board in a project that tracks its tasks elsewhere.
pub(crate) const CHAT_FOLDER: &str = ".fluid/tasks";

pub(crate) fn local_enabled(project: &Project) -> bool {
    let configured = &project.settings.task_providers;
    configured.is_empty() || configured.iter().any(|provider| provider == "local")
}

fn scan(project: &Project) -> (Vec<Task>, Vec<TaskWarning>) {
    let mut warnings = Vec::new();
    let folders: &[&str] = if local_enabled(project) {
        &[ISSUES_FOLDER, CHAT_FOLDER]
    } else {
        &[CHAT_FOLDER]
    };

    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut seen = BTreeSet::new();
    let mut tasks = Vec::new();

    for repo in repos {
        for folder in folders {
            let directory = root.join(repo.local_path().unwrap_or(".")).join(folder);
            let entries = match fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    warnings.push(TaskWarning {
                        path: workspace_path(repo, folder),
                        message: format!(
                            "cannot read local issues in repo `{}`: {error}",
                            repo.key
                        ),
                    });
                    continue;
                }
            };
            let mut names = entries
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    entry
                        .path()
                        .extension()
                        .is_some_and(|ext| ext == "md")
                        .then_some(name)
                })
                .collect::<Vec<_>>();
            names.sort();

            for name in names {
                let in_repo = format!("{folder}/{name}");
                let relative = workspace_path(repo, &in_repo);
                let file = match project.scope_path(&repo.key, &in_repo) {
                    Ok(scoped) => scoped.absolute_path,
                    Err(error) => {
                        warnings.push(warn(
                            &relative,
                            format!("invalid issue path `{relative}`: {error}"),
                        ));
                        continue;
                    }
                };
                let text = match fs::read_to_string(&file) {
                    Ok(text) => text,
                    Err(error) => {
                        warnings.push(warn(
                            &relative,
                            format!("cannot read issue `{relative}`: {error}"),
                        ));
                        continue;
                    }
                };
                let task = match parse_local_issue(&text) {
                    Ok(issue) => {
                        for message in issue.warnings {
                            warnings.push(warn(
                                &relative,
                                format!("issue `{relative}`: {message}; loaded as todo"),
                            ));
                        }
                        issue.task
                    }
                    Err(error) => {
                        warnings.push(warn(
                            &relative,
                            format!("invalid issue `{relative}`: {error}"),
                        ));
                        continue;
                    }
                };
                if !seen.insert(task.key.clone()) {
                    warnings.push(warn(
                        &relative,
                        format!(
                            "duplicate task `{}` in repo `{}`; skipped",
                            task.key, repo.key
                        ),
                    ));
                    continue;
                }
                tasks.push(task);
            }
        }
    }
    tasks.sort_by(|left, right| left.key.cmp(&right.key));
    (tasks, warnings)
}

/// Workspace-relative path, so warnings from different repos never collide on `.claude/issues/x`.
fn workspace_path(repo: &fluid_core::Repo, in_repo: &str) -> String {
    match repo.local_path().unwrap_or("").trim_end_matches('/') {
        "." | "" => in_repo.to_string(),
        base => format!("{base}/{in_repo}"),
    }
}

fn warn(path: &str, message: String) -> TaskWarning {
    TaskWarning {
        path: path.to_string(),
        message,
    }
}
