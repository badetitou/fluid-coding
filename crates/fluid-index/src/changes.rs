//! Working-tree changes from real git output. Git is optional: a missing binary or a failed command
//! yields a warning and an empty `Changed`, never a panic or invented files.

use std::{collections::BTreeSet, path::Path, process::Command};

use fluid_core::{CodeGraph, Project, validate_relative_path};

use crate::Changed;

/// Changed files and symbols. With `base`, committed work since that ref is included too, so a
/// review of a task branch shows what the agent committed as well as what is still uncommitted.
pub(crate) fn collect(
    project: &Project,
    graph: &CodeGraph,
    base: Option<&str>,
    warnings: &mut Vec<String>,
) -> Changed {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut files = BTreeSet::new();

    for repo in repos {
        let repo_root = root.join(repo.local_path().unwrap_or("."));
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
        if let Some(base) = base {
            for path in committed_paths(&repo_root, base, &repo.key, warnings) {
                files.insert(format!("{}/{}", repo.key, path));
            }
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

/// Paths that differ between `base` and the working tree. Problems become warnings, never files.
fn committed_paths(
    repo_root: &Path,
    base: &str,
    repo_key: &str,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(["diff", "--name-only", base])
        .output();
    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|path| !path.is_empty())
            .filter(|path| validate_relative_path(path, false, "changed.path").is_ok())
            .map(str::to_string)
            .collect(),
        Ok(output) => {
            warnings.push(format!(
                "git diff against `{base}` failed for repo `{repo_key}`: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
            Vec::new()
        }
        Err(error) => {
            warnings.push(format!("git unavailable for repo `{repo_key}`: {error}"));
            Vec::new()
        }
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
/// Per-file diffs of the working tree against `base`, or against HEAD when no base is given.
pub fn collect_diffs(
    project: &Project,
    base: Option<&str>,
    warnings: &mut Vec<String>,
) -> Vec<fluid_core::FileDiff> {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut files = Vec::new();
    for repo in repos {
        let output = Command::new("git")
            .arg("-C")
            .arg(root.join(repo.local_path().unwrap_or(".")))
            .args([
                "diff",
                base.unwrap_or("HEAD"),
                "--no-color",
                "--no-ext-diff",
                "-U3",
            ])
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

/// Branch of the active repo and how many commits it is ahead of `base`. Missing git or a missing
/// base ref yields `None` fields plus a warning; nothing is guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentBranch {
    pub branch: Option<String>,
    pub ahead: Option<u32>,
}

pub fn current_branch(project: &Project, base: &str, warnings: &mut Vec<String>) -> CurrentBranch {
    let Some(repo) = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
    else {
        return CurrentBranch {
            branch: None,
            ahead: None,
        };
    };
    let dir = Path::new(&project.workspace_root).join(repo.local_path().unwrap_or("."));
    let branch =
        git_line(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]).filter(|name| name != "HEAD");
    if branch.is_none() {
        warnings.push(format!("no current branch for repo `{}`", repo.key));
    }
    let ahead = git_line(&dir, &["rev-list", "--count", &format!("{base}..HEAD")])
        .and_then(|count| count.parse::<u32>().ok());
    CurrentBranch { branch, ahead }
}

fn git_line(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// URL of `origin` in the active repo. The manifest value is the fallback when git is unavailable.
pub fn origin_url(project: &Project) -> Option<String> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)?;
    let local_dir = repo
        .local_path()
        .map(|path| Path::new(&project.workspace_root).join(path));
    local_dir
        .as_deref()
        .and_then(|dir| git_line(dir, &["remote", "get-url", "origin"]))
        .or_else(|| repo.remote_url.clone())
}

#[cfg(test)]
mod tests {
    use fluid_core::{Project, ProjectKind, Repo};

    use super::origin_url;

    fn remote_only_project() -> Project {
        Project {
            version: 1,
            id: "plexus-model".into(),
            name: "Plexus model".into(),
            kind: ProjectKind::Pharo,
            pharo_config: None,
            workspace_root: "~/.fluid-coding/projects/plexus-model".into(),
            repos: vec![Repo {
                key: "model".into(),
                path: None,
                remote_url: Some("https://github.com/badetitou/Model.git".into()),
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            }],
            active_repo: "model".into(),
            settings: Default::default(),
            relations: Vec::new(),
        }
    }

    #[test]
    fn origin_url_uses_the_declared_remote_without_a_local_git_dir() {
        assert_eq!(
            origin_url(&remote_only_project()),
            Some("https://github.com/badetitou/Model.git".into())
        );
    }
}
