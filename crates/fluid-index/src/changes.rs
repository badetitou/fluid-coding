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

/// Changed files, in the legacy key-prefixed form (`<repo key>/<path>`) that only counts and
/// `WorkspacePort::changed_files` use; the diffs and every analysis use the active repo's own paths
/// (see `collect_diffs`). With `base`, committed work since that ref is included too, so a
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
///
/// Path rule (#311): the Model, the review state and every analysis are rooted at the ACTIVE repo, so its
/// diff paths are relative to that repo, with no prefix. Any other repo of a multi-repo project is
/// outside that root and keeps its key as prefix (`<key>/<path>`), which also keeps paths unique. A repo
/// without a local checkout has nothing to diff and is skipped. `--relative` makes git print paths
/// relative to the repo directory even when that directory is inside a larger git repository.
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
        let Some(local) = repo.local_path() else {
            continue;
        };
        let dir = root.join(local);
        let args = [
            "diff",
            base.unwrap_or("HEAD"),
            "--no-color",
            "--no-ext-diff",
            "--relative",
            "-U3",
        ];
        let prefix = if repo.key == project.active_repo {
            ""
        } else {
            repo.key.as_str()
        };
        match git::text_lossy(&dir, &args) {
            Ok(patch) => files.extend(fluid_core::parse_unified_diff(&patch, prefix)),
            Err(error) => warn(warnings, &repo.key, "git diff", &error),
        }
    }
    files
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

    use super::{collect_diffs, origin_url};

    fn git(dir: &std::path::Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@e.com"])
            .args(args)
            .current_dir(dir)
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        assert!(ok, "git {args:?}");
    }

    /// A git repo at `dir` with `src/a.ts` committed, then edited.
    fn edited_repo(dir: &std::path::Path) {
        std::fs::create_dir_all(dir.join("src")).expect("dir");
        std::fs::write(dir.join("src/a.ts"), "one\n").expect("file");
        git(dir, &["init", "-q", "-b", "main"]);
        git(dir, &["add", "."]);
        git(dir, &["commit", "-q", "-m", "init"]);
        std::fs::write(dir.join("src/a.ts"), "two\n").expect("edit");
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("fluid-diff-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        root
    }

    fn repo(key: &str, path: Option<&str>) -> Repo {
        Repo {
            key: key.into(),
            path: path.map(str::to_string),
            ..remote_only_project().repos.remove(0)
        }
    }

    fn paths(project: &Project) -> (Vec<String>, Vec<String>) {
        let mut warnings = Vec::new();
        let files = collect_diffs(project, None, &mut warnings);
        (files.into_iter().map(|f| f.path).collect(), warnings)
    }

    /// The active repo's diff paths are the Model's file keys: relative to the active repo, with no
    /// prefix, whether it is at the workspace root or nested (`path = "web"`). Key `app` never appears.
    #[test]
    fn the_active_repo_diff_paths_are_relative_to_that_repo() {
        let root = scratch("root");
        edited_repo(&root);
        let mut project = remote_only_project();
        project.workspace_root = root.to_string_lossy().into_owned();
        project.repos = vec![repo("app", Some("."))];
        project.active_repo = "app".into();
        assert_eq!(paths(&project).0, ["src/a.ts"]);
        let _ = std::fs::remove_dir_all(&root);

        let root = scratch("nested");
        edited_repo(&root.join("web"));
        project.workspace_root = root.to_string_lossy().into_owned();
        project.repos = vec![repo("app", Some("web"))];
        let (found, warnings) = paths(&project);
        assert_eq!(found, ["src/a.ts"], "{warnings:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A repo directory that is not its own git root: git would print toplevel-relative paths
    /// (`web/src/a.ts`); `--relative` keeps them relative to the directory, so nothing is doubled.
    #[test]
    fn a_repo_directory_inside_a_larger_git_repo_does_not_double_its_path() {
        let root = scratch("inner");
        edited_repo(&root);
        std::fs::create_dir_all(root.join("web/src")).expect("dir");
        std::fs::write(root.join("web/src/b.ts"), "x\n").expect("file");
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "web"]);
        std::fs::write(root.join("web/src/b.ts"), "y\n").expect("edit");
        let mut project = remote_only_project();
        project.workspace_root = root.to_string_lossy().into_owned();
        project.repos = vec![repo("app", Some("web"))];
        project.active_repo = "app".into();
        assert_eq!(
            paths(&project).0,
            ["src/b.ts"],
            "the edit outside web/ is not this repo's"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Other repos keep their key as prefix; a remote-only repo has no checkout and adds no files.
    #[test]
    fn other_repos_are_key_prefixed_and_remote_only_repos_are_skipped() {
        let root = scratch("multi");
        edited_repo(&root.join("web"));
        edited_repo(&root.join("lib"));
        let mut project = remote_only_project();
        project.workspace_root = root.to_string_lossy().into_owned();
        project.repos = vec![
            repo("web", Some("web")),
            repo("lib", Some("lib")),
            repo("remote-a", None),
            repo("remote-b", None),
        ];
        project.active_repo = "web".into();
        let (found, warnings) = paths(&project);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(found, ["lib/src/a.ts", "src/a.ts"], "{warnings:?}");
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
