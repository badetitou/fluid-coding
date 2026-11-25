//! Working-tree changes from real git output. Git is optional: a missing binary or a failed command
//! yields a warning and an empty `Changed`, never a panic or invented files.

use std::{collections::BTreeSet, path::Path, process::Command};

use fluid_core::{CodeGraph, Project, validate_relative_path};

use crate::Changed;

pub(crate) fn collect(project: &Project, graph: &CodeGraph, warnings: &mut Vec<String>) -> Changed {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut files = BTreeSet::new();

    for repo in repos {
        let repo_root = root.join(&repo.path);
        let output = Command::new("git")
            .arg("-C")
            .arg(&repo_root)
            .arg("status")
            .arg("--porcelain")
            .output();
        let output = match output {
            Ok(output) if output.status.success() => output,
            Ok(output) => {
                let message = String::from_utf8_lossy(&output.stderr);
                warnings.push(format!(
                    "git status failed for repo `{}`: {}",
                    repo.key,
                    message.trim()
                ));
                continue;
            }
            Err(error) => {
                warnings.push(format!("git unavailable for repo `{}`: {error}", repo.key));
                continue;
            }
        };
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let Some(path) = status_path(line) else {
                continue;
            };
            if let Err(error) = validate_relative_path(&path, false, "changed.path") {
                warnings.push(format!(
                    "skipped changed path `{path}` in repo `{}`: {error}",
                    repo.key
                ));
                continue;
            }
            files.insert(format!("{}/{}", repo.key, path));
        }
    }

    let mut symbols = BTreeSet::new();
    for file in &files {
        let entities = graph.entities_in_file(file);
        if entities.is_empty() {
            warnings.push(format!("no indexed symbols for `{file}`"));
        }
        for entity in entities {
            symbols.insert(entity.key.clone());
        }
    }
    Changed {
        files: files.into_iter().collect(),
        symbols: symbols.into_iter().collect(),
    }
}

/// Porcelain lines are `XY path`; renames are `XY old -> new`.
fn status_path(line: &str) -> Option<String> {
    let rest = line.get(3..)?;
    let path = rest.split_once(" -> ").map_or(rest, |(_, target)| target);
    let path = path
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(path);
    if path.is_empty() {
        None
    } else {
        Some(path.replace("\\t", "\t").replace("\\n", "\n"))
    }
}

/// Per-file diffs of the working tree against `HEAD`, one repo at a time. Failures are warnings:
/// an unreadable repo contributes no files instead of invented ones.
pub fn collect_diffs(project: &Project, warnings: &mut Vec<String>) -> Vec<fluid_core::FileDiff> {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut files = Vec::new();
    for repo in repos {
        let output = Command::new("git")
            .arg("-C")
            .arg(root.join(&repo.path))
            .args(["diff", "HEAD", "--no-color", "--no-ext-diff", "-U3"])
            .output();
        match output {
            Ok(output) if output.status.success() => {
                let patch = String::from_utf8_lossy(&output.stdout);
                files.extend(fluid_core::parse_unified_diff(&patch, &repo.key));
            }
            Ok(output) => warnings.push(format!(
                "git diff failed for repo `{}`: {}",
                repo.key,
                String::from_utf8_lossy(&output.stderr).trim()
            )),
            Err(error) => {
                warnings.push(format!("git unavailable for repo `{}`: {error}", repo.key))
            }
        }
    }
    files
}
