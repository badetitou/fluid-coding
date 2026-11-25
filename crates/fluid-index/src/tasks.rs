//! Local tasks from real `.claude/issues/*.md` files, parsed by the pure core parser. Other task
//! providers remain snapshots supplied by upper layers; nothing is fetched here.

use std::{collections::BTreeSet, fs, path::Path};

use fluid_core::{Project, Task, parse_local_markdown};

pub(crate) fn load(project: &Project, warnings: &mut Vec<String>) -> Vec<Task> {
    let configured = &project.settings.task_providers;
    if !configured.is_empty() && !configured.iter().any(|provider| provider == "local") {
        return Vec::new();
    }

    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut seen = BTreeSet::new();
    let mut tasks = Vec::new();

    for repo in repos {
        let directory = root.join(&repo.path).join(".claude").join("issues");
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                warnings.push(format!(
                    "cannot read local issues in repo `{}`: {error}",
                    repo.key
                ));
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
            let relative = format!(".claude/issues/{name}");
            let file = match project.scope_path(&repo.key, &relative) {
                Ok(scoped) => scoped.absolute_path,
                Err(error) => {
                    warnings.push(format!("invalid issue path `{relative}`: {error}"));
                    continue;
                }
            };
            let text = match fs::read_to_string(&file) {
                Ok(text) => text,
                Err(error) => {
                    warnings.push(format!("cannot read issue `{relative}`: {error}"));
                    continue;
                }
            };
            let task = match parse_local_markdown(&text) {
                Ok(task) => task,
                Err(error) => {
                    warnings.push(format!("invalid issue `{relative}`: {error}"));
                    continue;
                }
            };
            if !seen.insert(task.key.clone()) {
                warnings.push(format!(
                    "duplicate task `{}` in repo `{}`; skipped",
                    task.key, repo.key
                ));
                continue;
            }
            tasks.push(task);
        }
    }
    tasks.sort_by(|left, right| left.key.cmp(&right.key));
    tasks
}
