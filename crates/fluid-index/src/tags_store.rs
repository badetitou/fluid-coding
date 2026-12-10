//! The tag files (ADR-0070): `.fluid/tags.json` holds the definitions (repository truth, committed);
//! `.fluid-coding/cache/tags/providers.json` holds each provider's last good tags (a gitignored cache).
//! Every write goes through a temp file and a rename, so a crash never leaves half a file.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use fluid_core::{ProvidedSet, TAG_DEFINITIONS_VERSION, TagDefinitions};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum TagStoreError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: String,
        source: std::io::Error,
    },
    #[error("cannot write {path}: {source}")]
    Write {
        path: String,
        source: std::io::Error,
    },
    /// The file exists but is not valid tag JSON. It is never overwritten without the user asking.
    #[error("{path} is not valid: {message}")]
    Invalid { path: String, message: String },
    #[error("{path} has version {found}, this build reads version {TAG_DEFINITIONS_VERSION}")]
    Unsupported { path: String, found: u32 },
}

impl TagStoreError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Read { .. } | Self::Write { .. } => "tags_io",
            Self::Invalid { .. } => "tags_file_invalid",
            Self::Unsupported { .. } => "tags_file_unsupported",
        }
    }
}

pub fn tags_path(root: &Path) -> PathBuf {
    root.join(".fluid").join("tags.json")
}

fn cache_path(root: &Path) -> PathBuf {
    root.join(".fluid-coding")
        .join("cache")
        .join("tags")
        .join("providers.json")
}

fn read_optional(path: &Path) -> Result<Option<String>, TagStoreError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(TagStoreError::Read {
            path: path.display().to_string(),
            source,
        }),
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), TagStoreError> {
    let fail = |source| TagStoreError::Write {
        path: path.display().to_string(),
        source,
    };
    let parent = path
        .parent()
        .ok_or_else(|| fail(std::io::Error::other("no parent directory")))?;
    fs::create_dir_all(parent).map_err(fail)?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, bytes).map_err(fail)?;
    fs::rename(&temp, path).map_err(fail)
}

/// A missing file is the empty definitions; a broken one is a typed error, never a silent reset.
pub fn read_tag_definitions(root: &Path) -> Result<TagDefinitions, TagStoreError> {
    let path = tags_path(root);
    let Some(text) = read_optional(&path)? else {
        return Ok(TagDefinitions::default());
    };
    let defs: TagDefinitions =
        serde_json::from_str(&text).map_err(|error| TagStoreError::Invalid {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
    if defs.version != TAG_DEFINITIONS_VERSION {
        return Err(TagStoreError::Unsupported {
            path: path.display().to_string(),
            found: defs.version,
        });
    }
    Ok(defs)
}

/// Writes `.fluid/tags.json` as stable, human-diffable JSON.
pub fn write_tag_definitions(root: &Path, defs: &TagDefinitions) -> Result<(), TagStoreError> {
    let path = tags_path(root);
    let mut text = serde_json::to_string_pretty(defs).map_err(|error| TagStoreError::Invalid {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    text.push('\n');
    write_atomic(&path, text.as_bytes())
}

/// One provider's last run: its last good tags and how the last attempt ended.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedProvider {
    pub set: ProvidedSet,
    /// Unix seconds of the last good run.
    pub computed_at: Option<u64>,
    /// Why the last attempt failed; the tags above are then stale.
    pub error: Option<String>,
}

pub fn read_provider_cache(root: &Path) -> BTreeMap<String, CachedProvider> {
    let path = cache_path(root);
    let parsed = read_optional(&path).map(|text| {
        text.map(|text| serde_json::from_str::<BTreeMap<String, CachedProvider>>(&text))
    });
    match parsed {
        Ok(Some(Ok(map))) => map,
        Ok(None) => BTreeMap::new(),
        Ok(Some(Err(error))) => {
            tracing::warn!(%error, path = %path.display(), "tag provider cache is invalid, ignoring it");
            BTreeMap::new()
        }
        Err(error) => {
            tracing::warn!(%error, "tag provider cache cannot be read, ignoring it");
            BTreeMap::new()
        }
    }
}

pub fn write_provider_cache(
    root: &Path,
    cache: &BTreeMap<String, CachedProvider>,
) -> Result<(), TagStoreError> {
    let path = cache_path(root);
    let bytes = serde_json::to_vec(cache).map_err(|error| TagStoreError::Invalid {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    write_atomic(&path, &bytes)
}

#[cfg(test)]
#[path = "tags_store_tests.rs"]
mod tests;
