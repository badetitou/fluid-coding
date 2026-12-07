//! The Finding Ledger file store: `.fluid-coding/ledger/feedback.json` in the project root, personal and
//! gitignored, versioned and written atomically like the review state (ADR-0065). The rules are in
//! `fluid_core::ledger`; this module only reads and writes.

use std::{
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{LEDGER_VERSION, StoredLedger};

use crate::review_state::atomic_write;

#[derive(Debug, thiserror::Error)]
pub enum LedgerError {
    /// The file has a newer `version`; it is left untouched and never rewritten.
    #[error("ledger file `{path}` has version {version}, newer than {LEDGER_VERSION}")]
    Unsupported { path: String, version: u64 },
    #[error("ledger: {0}")]
    Io(String),
}

/// A ledger read from disk; `recovered` is set when an unreadable file was set aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub ledger: StoredLedger,
    pub recovered: bool,
}

pub fn ledger_file(project_root: &Path) -> PathBuf {
    project_root.join(".fluid-coding/ledger/feedback.json")
}

fn io(path: &Path, error: impl std::fmt::Display) -> LedgerError {
    LedgerError::Io(format!("{}: {error}", path.display()))
}

/// No file is an empty ledger. A file that is not a v1 ledger is renamed to
/// `feedback.json.corrupt-<unix_seconds>` with a warning and the ledger starts empty (`recovered`).
/// A newer version is refused and left alone.
pub fn load(project_root: &Path, unix_seconds: u64) -> Result<Loaded, LedgerError> {
    let path = ledger_file(project_root);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Loaded {
                ledger: StoredLedger::empty(),
                recovered: false,
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            return set_aside(&path, unix_seconds, &error.to_string());
        }
        Err(error) => return Err(io(&path, error)),
    };
    let version = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|value| value.get("version").and_then(serde_json::Value::as_u64));
    if let Some(version) = version.filter(|version| *version > u64::from(LEDGER_VERSION)) {
        return Err(LedgerError::Unsupported {
            path: path.display().to_string(),
            version,
        });
    }
    match serde_json::from_str::<StoredLedger>(&text) {
        Ok(ledger) if ledger.version == LEDGER_VERSION => Ok(Loaded {
            ledger,
            recovered: false,
        }),
        Ok(_) => set_aside(&path, unix_seconds, "unsupported version"),
        Err(error) => set_aside(&path, unix_seconds, &error.to_string()),
    }
}

fn set_aside(path: &Path, unix_seconds: u64, why: &str) -> Result<Loaded, LedgerError> {
    // Never overwrite an earlier set-aside file: add a sequence suffix until the name is free.
    let mut aside = path.with_file_name(format!("feedback.json.corrupt-{unix_seconds}"));
    let mut seq = 1u32;
    while aside.exists() {
        aside = path.with_file_name(format!("feedback.json.corrupt-{unix_seconds}-{seq}"));
        seq += 1;
    }
    fs::rename(path, &aside).map_err(|error| io(path, error))?;
    tracing::warn!(file = %path.display(), moved_to = %aside.display(), why, "ledger unreadable, set aside");
    Ok(Loaded {
        ledger: StoredLedger::empty(),
        recovered: true,
    })
}

/// Writes the ledger atomically (temp file, fsync, rename).
pub fn save(project_root: &Path, ledger: &StoredLedger) -> Result<(), LedgerError> {
    let path = ledger_file(project_root);
    let text = serde_json::to_string_pretty(ledger).map_err(|error| io(&path, error))?;
    atomic_write(&path, &text).map_err(|error| io(&path, error))
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;
