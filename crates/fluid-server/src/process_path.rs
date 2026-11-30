//! Finds the executables that local agents and narrative adapters spawn. A server started from the
//! macOS app or a Finder launch inherits a minimal PATH, so Homebrew, the official installers
//! (`/usr/local/bin`) and the per-user install locations (`~/.local/bin`, `~/.opencode/bin`) are
//! searched after the inherited entries. npm's global bin (where `claude-agent-acp` and `codex-acp`
//! land) is asked of `npm prefix -g` once, and only when npm itself is found. No shell is evaluated.

use std::{
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

/// Install locations a GUI-launched process often lacks on PATH.
const EXTRA_DIRS: &[&str] = &["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin"];

/// Per-user install locations appended to the inherited PATH, relative to `HOME`.
const HOME_BIN_DIRS: &[&str] = &[
    ".local/bin",
    ".opencode/bin",
    ".npm-global/bin",
    ".volta/bin",
];

/// `npm prefix -g`, asked once per process. Only runs when npm is on a search location, so a machine
/// without npm pays nothing.
fn npm_global_bin() -> Option<PathBuf> {
    static PREFIX: OnceLock<Option<PathBuf>> = OnceLock::new();
    PREFIX
        .get_or_init(|| {
            let npm = find_in(&base_dirs(), "npm")?;
            let output = Command::new(npm)
                .args(["prefix", "-g"])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()?;
            let prefix = String::from_utf8(output.stdout).ok()?;
            let prefix = prefix.trim();
            (output.status.success() && !prefix.is_empty())
                .then(|| PathBuf::from(prefix).join("bin"))
        })
        .clone()
}

/// The newest Node installed under nvm: a directory listing, no shell. Version names sort as text,
/// which is good enough to prefer a later install.
fn nvm_bin(home: &OsStr) -> Option<PathBuf> {
    let versions = PathBuf::from(home).join(".nvm/versions/node");
    let mut names: Vec<_> = fs::read_dir(versions)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    names.sort();
    names.pop().map(|dir| dir.join("bin"))
}

/// The inherited PATH entries followed by the install locations above, in search order.
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = base_dirs();
    dirs.extend(npm_global_bin());
    dirs
}

fn base_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME");
    let mut dirs = search_dirs_from(std::env::var_os("PATH").as_deref(), home.as_deref());
    dirs.extend(home.as_deref().and_then(nvm_bin));
    dirs
}

/// Pure version of [`base_dirs`] without the nvm lookup, so the search order can be tested without touching the process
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
        write_program(&tools, "fluid-test-tool", 0o755);
        let found = find_in(&[empty, tools.clone()], "fluid-test-tool");
        assert_eq!(found, Some(tools.join("fluid-test-tool")));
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
                PathBuf::from("/Users/fluid/.npm-global/bin"),
                PathBuf::from("/Users/fluid/.volta/bin"),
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

    #[cfg(unix)]
    #[test]
    fn finds_an_acp_agent_installed_under_nvm_or_the_npm_global_dir() {
        let home = scratch_dir("nvm-home");
        let older = home.join(".nvm/versions/node/v18.0.0/bin");
        let newer = home.join(".nvm/versions/node/v20.1.0/bin");
        fs::create_dir_all(&older).expect("older");
        fs::create_dir_all(&newer).expect("newer");
        assert_eq!(nvm_bin(home.as_os_str()), Some(newer.clone()));
        write_program(&newer, "fluid-test-codex-acp", 0o755);
        let mut dirs = search_dirs_from(None, Some(home.as_os_str()));
        dirs.extend(nvm_bin(home.as_os_str()));
        assert_eq!(
            find_in(&dirs, "fluid-test-codex-acp"),
            Some(newer.join("fluid-test-codex-acp"))
        );
        let global = home.join(".npm-global/bin");
        fs::create_dir_all(&global).expect("global");
        write_program(&global, "fluid-test-claude-agent-acp", 0o755);
        assert_eq!(
            find_in(
                &search_dirs_from(None, Some(home.as_os_str())),
                "fluid-test-claude-agent-acp"
            ),
            Some(global.join("fluid-test-claude-agent-acp"))
        );
    }
}
