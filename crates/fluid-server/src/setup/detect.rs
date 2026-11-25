//! Bounded, read-only detection of the real local workspace. No writes and no process spawning.

use std::{
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{DetectedWorkspace, WorkspaceSource};

use super::scan;

/// Check the start directory plus at most ten parents.
const MAX_ANCESTORS: usize = 10;

/// Public entry point: the root hint comes from `FLUID_WORKSPACE` when it names `start`.
pub(crate) fn detect_workspace(start: &Path) -> DetectedWorkspace {
    let hint = if env_names(start) {
        WorkspaceSource::Env
    } else {
        WorkspaceSource::CurrentDir
    };
    detect_workspace_from(start, hint)
}

/// Pure path walk used by tests; `hint` describes where the search started, not what was found.
pub(crate) fn detect_workspace_from(start: &Path, hint: WorkspaceSource) -> DetectedWorkspace {
    let Some(root) = canonical_dir(start) else {
        return undetected(hint);
    };
    let mut candidate = root.clone();
    for _ in 0..=MAX_ANCESTORS {
        let configured = candidate.join(".fluid-coding/project.json").is_file();
        let git_root = candidate.join(".git").exists();
        if configured || git_root {
            let source = if configured {
                WorkspaceSource::Manifest
            } else {
                WorkspaceSource::GitRoot
            };
            return observed(&candidate, source, git_root, configured);
        }
        if !candidate.pop() {
            break;
        }
    }
    observed(&root, hint, false, false)
}

/// Chat text is untrusted. Remove path-looking tokens so they cannot replace a detected root.
pub(crate) fn strip_chat_paths(text: &str) -> String {
    text.split_whitespace()
        .filter(|token| !looks_like_path(token))
        .collect::<Vec<_>>()
        .join(" ")
}

fn looks_like_path(token: &str) -> bool {
    let trimmed = token.trim_matches(|c: char| matches!(c, ',' | ';' | '.' | ':' | ')' | '"'));
    trimmed.starts_with("~/") || trimmed.starts_with('/')
}

fn env_names(start: &Path) -> bool {
    let Some(value) = std::env::var_os("FLUID_WORKSPACE") else {
        return false;
    };
    let Some(expected) = canonical_dir(start) else {
        return false;
    };
    canonical_dir(&PathBuf::from(value)) == Some(expected)
}

fn canonical_dir(path: &Path) -> Option<PathBuf> {
    if let Ok(root) = fs::canonicalize(path) {
        return root.is_dir().then_some(root);
    }
    // A relative path can still be useful when canonicalization failed (e.g. a dangling symlink).
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    absolute.is_dir().then_some(absolute)
}

fn observed(
    root: &Path,
    source: WorkspaceSource,
    git_root: bool,
    configured: bool,
) -> DetectedWorkspace {
    let root_text = slash(root);
    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| root_text.clone());
    // `scan` uses `file_type()`, so symlinked subdirectories are never followed out of the root.
    let repo_paths = scan(root)
        .map(|found| found.checkouts)
        .unwrap_or_else(|_| vec![".".to_string()]);
    DetectedWorkspace {
        root: root_text,
        name,
        git_root,
        configured,
        source,
        repo_paths,
    }
}

fn undetected(source: WorkspaceSource) -> DetectedWorkspace {
    DetectedWorkspace {
        root: String::new(),
        name: String::new(),
        git_root: false,
        configured: false,
        source,
        repo_paths: Vec::new(),
    }
}

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "fluid-detect-{name}-{nanos}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("temp base");
        path
    }

    #[test]
    fn prefers_the_nearest_manifest_over_a_parent_git_root() {
        let base = temp("nearest");
        fs::create_dir_all(base.join(".git")).expect("outer git");
        let inner = base.join("packages/app");
        fs::create_dir_all(inner.join(".fluid-coding")).expect("config dir");
        fs::write(inner.join(".fluid-coding/project.json"), "{}").expect("manifest");
        let detected = detect_workspace_from(&inner, WorkspaceSource::CurrentDir);
        assert_eq!(
            detected.root,
            slash(&fs::canonicalize(&inner).expect("canonical"))
        );
        assert_eq!(detected.name, "app");
        assert_eq!(detected.source, WorkspaceSource::Manifest);
        assert!(detected.configured);
        assert!(!detected.git_root);
        assert_eq!(detected.repo_paths, ["."]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_parent_git_root_becomes_the_workspace_root() {
        let base = temp("git");
        fs::create_dir_all(base.join(".git")).expect("git dir");
        let start = base.join("apps/web");
        fs::create_dir_all(&start).expect("nested dir");
        let detected = detect_workspace_from(&start, WorkspaceSource::Env);
        assert_eq!(
            detected.root,
            slash(&fs::canonicalize(&base).expect("canonical"))
        );
        assert_eq!(detected.name, base.file_name().unwrap().to_string_lossy());
        assert_eq!(detected.source, WorkspaceSource::GitRoot);
        assert!(detected.git_root);
        assert!(!detected.configured);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn falls_back_to_the_start_directory_and_keeps_the_hint() {
        let base = temp("fallback");
        let detected = detect_workspace_from(&base, WorkspaceSource::CurrentDir);
        assert_eq!(
            detected.root,
            slash(&fs::canonicalize(&base).expect("canonical"))
        );
        assert_eq!(detected.source, WorkspaceSource::CurrentDir);
        assert!(!detected.git_root);
        assert!(!detected.configured);
        assert_eq!(detected.repo_paths, ["."]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn ancestor_walk_stops_after_ten_parents() {
        let base = temp("bounded");
        fs::create_dir_all(base.join(".git")).expect("distant git root");
        let mut deep = base.clone();
        for level in 1..=12 {
            deep.push(format!("level{level}"));
        }
        fs::create_dir_all(&deep).expect("deep directory");
        let detected = detect_workspace_from(&deep, WorkspaceSource::CurrentDir);
        assert_eq!(
            detected.root,
            slash(&fs::canonicalize(&deep).expect("canonical"))
        );
        assert_eq!(detected.source, WorkspaceSource::CurrentDir);
        assert!(!detected.git_root);
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_directories_are_not_reported_as_checkouts() {
        use std::os::unix::fs::symlink;

        let base = temp("symlink");
        let root = base.join("project");
        let outside = base.join("outside");
        fs::create_dir_all(root.join(".git")).expect("git dir");
        fs::create_dir_all(outside.join(".git")).expect("outside git dir");
        symlink(&outside, root.join("linked")).expect("symlink");
        let detected = detect_workspace_from(&root, WorkspaceSource::CurrentDir);
        assert_eq!(detected.repo_paths, ["."]);
        assert!(!detected.repo_paths.iter().any(|path| path == "linked"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_directory_yields_an_empty_detection() {
        let detected = detect_workspace(Path::new("/definitely/not/a/fluid/workspace"));
        assert!(detected.root.is_empty());
        assert!(detected.repo_paths.is_empty());
    }

    #[test]
    fn chat_paths_are_stripped_without_losing_the_request() {
        assert_eq!(
            strip_chat_paths("Refine project Atlas at /tmp/other, keep typescript"),
            "Refine project Atlas at keep typescript"
        );
        assert_eq!(strip_chat_paths("work on ~/dev/other"), "work on");
    }
}
