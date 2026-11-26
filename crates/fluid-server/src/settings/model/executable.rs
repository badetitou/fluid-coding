//! Deterministic PATH lookup used by the settings view.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

/// Deterministic PATH lookup of a single program. Never spawns a process or evaluates a shell.
pub fn find_executable(path_env: Option<&OsStr>, program: &str) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.contains(std::path::MAIN_SEPARATOR) || program.contains('/') {
        return is_executable_file(&PathBuf::from(program)).then(|| PathBuf::from(program));
    }
    let path_env = path_env?;
    std::env::split_paths(path_env)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable_file(candidate))
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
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
