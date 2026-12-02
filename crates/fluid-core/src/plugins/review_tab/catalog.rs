use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::{
    ReviewTab, ReviewTabErrorCode, ReviewTabManifest, ReviewTabManifestError,
    parse_review_tab_manifest,
};

/// Where a tab comes from: shipped with fluid-coding, or the project's `.fluid/plugins/`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReviewTabSource {
    Builtin,
    Project,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTabEntry {
    #[serde(flatten)]
    pub manifest: ReviewTabManifest,
    pub source: ReviewTabSource,
}

/// A refused plugin: shown to the user, never a panic and never a silent skip.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTabPluginError {
    /// Manifest path relative to the workspace root, or the built-in id.
    pub path: String,
    pub code: ReviewTabErrorCode,
    pub message: String,
}

/// `GET /api/review/tabs`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTabCatalog {
    pub tabs: Vec<ReviewTabEntry>,
    #[serde(default)]
    pub errors: Vec<ReviewTabPluginError>,
}

/// One manifest file as the I/O layer read it: its text, or why it could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewTabPluginFile {
    pub path: String,
    pub contents: Result<String, String>,
}

impl ReviewTabCatalog {
    /// Built-ins first, in their order, then project plugins in the order given (the I/O layer
    /// sorts by path). An invalid or duplicate plugin becomes an error; the others still load.
    pub fn build(builtin: &[Box<dyn ReviewTab>], files: Vec<ReviewTabPluginFile>) -> Self {
        let mut catalog = Self::default();
        let mut ids = HashSet::new();
        let candidates = builtin
            .iter()
            .map(|tab| {
                let manifest = tab.manifest();
                let path = format!("builtin:{}", manifest.id);
                let checked = manifest.validate().map(|()| manifest);
                (path, ReviewTabSource::Builtin, checked)
            })
            .chain(files.into_iter().map(|file| {
                let checked = file
                    .contents
                    .map_err(|reason| {
                        ReviewTabManifestError::new(ReviewTabErrorCode::Unreadable, reason)
                    })
                    .and_then(|text| parse_review_tab_manifest(&text));
                (file.path, ReviewTabSource::Project, checked)
            }));
        for (path, source, checked) in candidates {
            let result = checked.and_then(|manifest| {
                if ids.insert(manifest.id.clone()) {
                    Ok(manifest)
                } else {
                    Err(ReviewTabManifestError::new(
                        ReviewTabErrorCode::DuplicateId,
                        format!("a tab with id `{}` is already registered", manifest.id),
                    ))
                }
            });
            match result {
                Ok(manifest) => catalog.tabs.push(ReviewTabEntry { manifest, source }),
                Err(error) => catalog.errors.push(ReviewTabPluginError {
                    path,
                    code: error.code,
                    message: error.message,
                }),
            }
        }
        catalog
    }
}
