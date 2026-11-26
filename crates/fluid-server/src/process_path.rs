//! Finds the executables that local agents and narrative adapters spawn. A server started from the
//! macOS app or a Finder launch inherits a minimal PATH, so Homebrew, the official Ollama installer
//! (`/usr/local/bin`) and the per-user install locations (`~/.local/bin`, `~/.opencode/bin`) are
//! searched after the inherited entries. A stat only: no shell is evaluated and nothing is spawned
//! here.

use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
};

/// Install locations a GUI-launched process often lacks on PATH.
const EXTRA_DIRS: &[&str] = &["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin"];

/// Per-user install locations appended to the inherited PATH, relative to `HOME`.
const HOME_BIN_DIRS: &[&str] = &[".local/bin", ".opencode/bin"];

/// The inherited PATH entries followed by the install locations above, in search order.
fn search_dirs() -> Vec<PathBuf> {
    search_dirs_from(
        std::env::var_os("PATH").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
}

/// Pure version of [`search_dirs`], so the search order can be tested without touching the process
/// environment.
fn search_dirs_from(path: Option<&OsStr>, home: Option<&OsStr>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = path
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .collect();
    dirs.extend(EXTRA_DIRS.iter().map(PathBuf::from));
    if let Some(home) = home {
        dirs.extend(
            HOME_BIN_DIRS
                .iter()
                .map(|relative| PathBuf::from(home).join(relative)),
        );
    }
    dirs
}

/// Absolute path of an executable program, or `None` when no search location has it. A name that
/// already contains a slash is checked as given.
pub(crate) fn find_program(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let path = PathBuf::from(program);
        return is_executable(&path).then_some(path);
    }
    find_in(&search_dirs(), program)
}

/// The path to spawn: the resolved executable, or the name unchanged so the spawn error reports
/// the program exactly as configured.
pub(crate) fn resolve_program(program: &str) -> PathBuf {
    find_program(program).unwrap_or_else(|| PathBuf::from(program))
}

/// PATH for a child process: the same directories `find_program` searches, joined in order.
pub(crate) fn child_path() -> Option<OsString> {
    std::env::join_paths(search_dirs()).ok()
}

fn find_in(dirs: &[PathBuf], program: &str) -> Option<PathBuf> {
    dirs.iter()
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

pub(crate) fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fluid-process-path-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[cfg(unix)]
    fn write_program(dir: &Path, name: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        fs::write(&path, "#!/bin/sh\n").expect("write program");
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("chmod");
    }

    #[cfg(unix)]
    #[test]
    fn finds_an_executable_in_a_later_search_directory() {
        let empty = scratch_dir("empty");
        let tools = scratch_dir("tools");
        write_program(&tools, "fluid-test-ollama", 0o755);
        let found = find_in(&[empty, tools.clone()], "fluid-test-ollama");
        assert_eq!(found, Some(tools.join("fluid-test-ollama")));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_without_the_execute_bit_is_not_a_program() {
        let dir = scratch_dir("noexec");
        write_program(&dir, "fluid-test-plain", 0o644);
        assert_eq!(
            find_in(std::slice::from_ref(&dir), "fluid-test-plain"),
            None
        );
    }

    #[test]
    fn a_missing_program_resolves_to_its_own_name() {
        assert_eq!(
            resolve_program("fluid-definitely-missing-program"),
            PathBuf::from("fluid-definitely-missing-program")
        );
    }

    #[test]
    fn searches_user_bin_dirs_after_the_inherited_and_system_dirs() {
        let dirs = search_dirs_from(
            Some(OsStr::new("/custom/bin")),
            Some(OsStr::new("/Users/fluid")),
        );
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/custom/bin"),
                PathBuf::from("/opt/homebrew/bin"),
                PathBuf::from("/opt/homebrew/sbin"),
                PathBuf::from("/usr/local/bin"),
                PathBuf::from("/Users/fluid/.local/bin"),
                PathBuf::from("/Users/fluid/.opencode/bin"),
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn finds_an_opencode_installed_under_home_without_an_inherited_path() {
        let home = scratch_dir("home");
        let bin = home.join(".opencode/bin");
        fs::create_dir_all(&bin).expect("opencode bin dir");
        write_program(&bin, "fluid-test-opencode", 0o755);
        let found = find_in(
            &search_dirs_from(None, Some(home.as_os_str())),
            "fluid-test-opencode",
        );
        assert_eq!(found, Some(bin.join("fluid-test-opencode")));
    }
}
