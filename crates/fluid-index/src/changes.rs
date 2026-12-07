//! Working-tree changes from real git output. Git is optional: a missing binary or a failed command
//! yields a warning and an empty `Changed`, never a panic or invented files.

use std::{collections::BTreeSet, path::Path};

use fluid_core::{CurrentBranch, GitError, Project, validate_relative_path};

use crate::{Changed, git};

/// A failed git call as a warning: git that never ran is "unavailable", git that refused is `what`
/// failed, with git's own message.
fn warn(warnings: &mut Vec<String>, repo_key: &str, what: &str, error: &GitError) {
    warnings.push(match error {
        GitError::Spawn(message) => format!("git unavailable for repo `{repo_key}`: {message}"),
        other => format!("{what} failed for repo `{repo_key}`: {other}"),
    });
}

/// Changed files. With `base`, committed work since that ref is included too, so a
/// review of a task branch shows what the agent committed as well as what is still uncommitted.
pub(crate) fn collect(
    project: &Project,
    base: Option<&str>,
    warnings: &mut Vec<String>,
) -> Changed {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut files = BTreeSet::new();

    for repo in repos {
        let repo_root = root.join(repo.local_path().unwrap_or("."));
        let status = match git::text(&repo_root, &["status", "--porcelain"]) {
            Ok(status) => status,
            Err(error) => {
                warn(warnings, &repo.key, "git status", &error);
                continue;
            }
        };
        for line in status.lines() {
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

    Changed {
        files: files.into_iter().collect(),
    }
}

/// Paths that differ between `base` and the working tree. Problems become warnings, never files.
fn committed_paths(
    repo_root: &Path,
    base: &str,
    repo_key: &str,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    match git::text(repo_root, &["diff", "--name-only", base]) {
        Ok(names) => names
            .lines()
            .filter(|path| !path.is_empty())
            .filter(|path| validate_relative_path(path, false, "changed.path").is_ok())
            .map(str::to_string)
            .collect(),
        Err(error) => {
            warn(
                warnings,
                repo_key,
                &format!("git diff against `{base}`"),
                &error,
            );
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

/// Per-file diffs of the working tree against `base`, or against HEAD when no base is given, one repo
/// at a time. Failures are warnings: an unreadable repo contributes no files instead of invented ones.
pub(crate) fn collect_diffs(
    project: &Project,
    base: Option<&str>,
    warnings: &mut Vec<String>,
) -> Vec<fluid_core::FileDiff> {
    let root = Path::new(&project.workspace_root);
    let mut repos = project.repos.iter().collect::<Vec<_>>();
    repos.sort_by(|left, right| left.key.cmp(&right.key));
    let mut files = Vec::new();
    for repo in repos {
        let dir = root.join(repo.local_path().unwrap_or("."));
        let args = [
            "diff",
            base.unwrap_or("HEAD"),
            "--no-color",
            "--no-ext-diff",
            "-U3",
        ];
        match git::text_lossy(&dir, &args) {
            Ok(patch) => files.extend(fluid_core::parse_unified_diff(
                &patch,
                repo_dir_prefix(repo.local_path()),
            )),
            Err(error) => warn(warnings, &repo.key, "git diff", &error),
        }
    }
    files
}

/// The diff path prefix of a repo: its directory under the workspace root, empty at the root. Not the
/// repo key: Model, review state and analyses all use paths relative to the root (#311).
fn repo_dir_prefix(local_path: Option<&str>) -> &str {
    let dir = local_path.unwrap_or(".").trim_start_matches("./");
    let dir = dir.trim_end_matches('/');
    if dir == "." { "" } else { dir }
}

/// Branch of the active repo and how many commits it is ahead of `base`. Missing git or a missing
/// base ref yields `None` fields plus a warning; nothing is guessed.
pub(crate) fn current_branch(
    project: &Project,
    base: &str,
    warnings: &mut Vec<String>,
) -> CurrentBranch {
    let (Some(repo), Some(dir)) = (
        project
            .repos
            .iter()
            .find(|repo| repo.key == project.active_repo),
        git::active_repo_dir(project),
    ) else {
        return CurrentBranch {
            branch: None,
            ahead: None,
        };
    };
    let branch = match git::line(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        Ok(Some(name)) if name != "HEAD" => Some(name),
        Ok(_) => {
            warnings.push(format!("no current branch for repo `{}`", repo.key));
            None
        }
        Err(error) => {
            warnings.push(format!(
                "no current branch for repo `{}`: {error}",
                repo.key
            ));
            None
        }
    };
    let ahead = match git::line(&dir, &["rev-list", "--count", &format!("{base}..HEAD")]) {
        Ok(count) => count.and_then(|count| count.parse::<u32>().ok()),
        Err(error) => {
            warnings.push(format!(
                "no commit count against `{base}` for repo `{}`: {error}",
                repo.key
            ));
            None
        }
    };
    CurrentBranch { branch, ahead }
}

/// URL of `origin` in the active repo. The manifest value is the fallback when git has none or
/// cannot run; why git gave nothing is logged.
pub(crate) fn origin_url(project: &Project) -> Option<String> {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)?;
    let local_dir = repo
        .local_path()
        .map(|path| Path::new(&project.workspace_root).join(path));
    let from_git = local_dir.as_deref().and_then(|dir| {
        git::line(dir, &["remote", "get-url", "origin"])
            .inspect_err(
                |error| tracing::warn!(repo = %repo.key, %error, "origin url: git gave none"),
            )
            .ok()
            .flatten()
    });
    from_git.or_else(|| repo.remote_url.clone())
}

#[cfg(test)]
mod tests {
    use fluid_core::{Project, ProjectKind, Repo};

    use super::{collect_diffs, origin_url, repo_dir_prefix};

    #[test]
    fn the_diff_prefix_is_the_repo_directory_not_its_key() {
        assert_eq!(repo_dir_prefix(Some(".")), "");
        assert_eq!(repo_dir_prefix(None), "");
        assert_eq!(repo_dir_prefix(Some("./")), "");
        assert_eq!(repo_dir_prefix(Some("repos/app/")), "repos/app");
    }

    /// A configured repo with key `app` at the root: `/api/changes` paths are the Model's and the
    /// review state's, not `app/...` (#311).
    #[test]
    fn diff_paths_do_not_carry_the_repo_key() {
        let root = std::env::temp_dir().join(format!("fluid-diff-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).expect("dir");
        std::fs::write(root.join("src/a.ts"), "one\n").expect("file");
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@e.com"])
                .args(args)
                .current_dir(&root)
                .output()
                .map(|out| out.status.success())
                .unwrap_or(false);
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "init"]);
        std::fs::write(root.join("src/a.ts"), "two\n").expect("edit");
        let mut project = remote_only_project();
        project.workspace_root = root.to_string_lossy().into_owned();
        project.repos[0].key = "app".into();
        project.repos[0].path = Some(".".into());
        project.active_repo = "app".into();
        let mut warnings = Vec::new();
        let files = collect_diffs(&project, None, &mut warnings);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            ["src/a.ts"],
            "{warnings:?}"
        );
    }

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
