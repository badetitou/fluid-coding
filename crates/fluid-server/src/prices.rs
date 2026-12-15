//! Loading the repository's price table (#376). The table and all estimates are pure in
//! `fluid-core`; this module only reads `.fluid/prices.json` and says why it could not be used.
//! A missing file is normal; a malformed one is reported by the caller and never guessed around.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use fluid_core::{PriceTable, PriceTableError};

/// Why a repository price file could not be used.
#[derive(Debug)]
pub(crate) enum PriceLoadError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    Invalid(PriceTableError),
}

impl fmt::Display for PriceLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(f, "reading price file {}: {source}", path.display())
            }
            Self::Parse { path, source } => {
                write!(f, "parsing price file {}: {source}", path.display())
            }
            Self::Invalid(error) => write!(f, "invalid price table: {error}"),
        }
    }
}

impl std::error::Error for PriceLoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::Invalid(error) => Some(error),
        }
    }
}

impl From<PriceTableError> for PriceLoadError {
    fn from(error: PriceTableError) -> Self {
        Self::Invalid(error)
    }
}

/// Reads `<root>/.fluid/prices.json`; an absent file means the built-in table, versioned with the
/// code. Callers trace a returned error and fall back rather than failing a request.
pub(crate) fn load(root: &Path) -> Result<PriceTable, PriceLoadError> {
    let path = root.join(".fluid/prices.json");
    if !path.exists() {
        return Ok(PriceTable::builtin());
    }
    let text = std::fs::read_to_string(&path).map_err(|source| PriceLoadError::Read {
        path: path.clone(),
        source,
    })?;
    let table: PriceTable =
        serde_json::from_str(&text).map_err(|source| PriceLoadError::Parse {
            path: path.clone(),
            source,
        })?;
    table.validate()?;
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::Cost;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn root() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("fluid-prices-{nanos}-{}", std::process::id()));
        std::fs::create_dir_all(path.join(".fluid")).expect("price dir");
        path
    }

    #[test]
    fn a_missing_file_uses_the_builtin_table() {
        let root = root();
        let table = load(&root).expect("no override");
        assert_eq!(table.currency, "USD");
        assert!(matches!(
            fluid_core::estimate_turn_cost(
                Some("sonnet"),
                Some(&fluid_core::TokenUsage { input: 1_000_000, output: 0, cache_read: 0, ..Default::default() }),
                &table,
            ),
            Some(Cost { amount, .. }) if (amount - 3.0).abs() < 1e-9
        ));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_valid_override_is_used() {
        let root = root();
        std::fs::write(
            root.join(".fluid/prices.json"),
            r#"{"currency":"EUR","models":[{"name":"sonnet","rates":{"input":2,"output":4,"cacheRead":0.5}}]}"#,
        )
        .expect("override");
        let table = load(&root).expect("valid override");
        assert_eq!(table.currency, "EUR");
        let cost = fluid_core::estimate_turn_cost(
            Some("sonnet"),
            Some(&fluid_core::TokenUsage {
                input: 1_000_000,
                output: 0,
                cache_read: 0,
                ..Default::default()
            }),
            &table,
        )
        .expect("priced");
        assert_eq!(cost.currency, "EUR");
        assert_eq!(cost.amount, 2.0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_malformed_file_has_a_typed_error() {
        let root = root();
        std::fs::write(root.join(".fluid/prices.json"), "{ not json").expect("bad override");
        assert!(matches!(load(&root), Err(PriceLoadError::Parse { .. })));
        std::fs::write(
            root.join(".fluid/prices.json"),
            r#"{"currency":"","models":[]}"#,
        )
        .expect("invalid override");
        assert!(matches!(load(&root), Err(PriceLoadError::Invalid(_))));
        let _ = std::fs::remove_dir_all(root);
    }
}
