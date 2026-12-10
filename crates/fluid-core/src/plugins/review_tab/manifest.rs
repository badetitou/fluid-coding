use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fmt};

/// Longest tab title the review bar shows without truncation.
pub const MAX_REVIEW_TAB_TITLE: usize = 40;
/// Longest tab id; the id is also the URL segment under `/review/`.
pub const MAX_REVIEW_TAB_ID: usize = 40;

/// The renderer a review tab uses. The web keeps one renderer per kind; a plugin picks one.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewTabKind {
    Changes,
    SessionAnalysis,
    StructureMatrix,
    StructureGraph,
    /// The architectural map (ADR-0081): reads `tags.map` with a parameter body.
    ArchitecturalMap,
    /// Draws the `{ state, data }` of any plugin analysis result (ADR-0064 R4i).
    PluginResult,
}

impl ReviewTabKind {
    /// What a tab of this kind reads; its manifest must declare it.
    pub fn required_capability(self) -> ReviewTabCapability {
        match self {
            Self::Changes => ReviewTabCapability::DiffRead,
            Self::SessionAnalysis => ReviewTabCapability::SessionsRead,
            Self::StructureMatrix | Self::StructureGraph => ReviewTabCapability::StructureRead,
            Self::ArchitecturalMap | Self::PluginResult => ReviewTabCapability::AnalysisRead,
        }
    }
}

/// Data a review tab may read. Declared, never granted implicitly.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ReviewTabCapability {
    #[serde(rename = "diff:read")]
    DiffRead,
    #[serde(rename = "sessions:read")]
    SessionsRead,
    #[serde(rename = "structure:read")]
    StructureRead,
    #[serde(rename = "analysis:read")]
    AnalysisRead,
}

impl fmt::Display for ReviewTabCapability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::DiffRead => "diff:read",
            Self::SessionsRead => "sessions:read",
            Self::StructureRead => "structure:read",
            Self::AnalysisRead => "analysis:read",
        })
    }
}

/// `.fluid/plugins/<dir>/plugin.json`: what a review-tab plugin is and what it reads.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewTabManifest {
    pub id: String,
    pub version: String,
    pub title: String,
    pub kind: ReviewTabKind,
    #[serde(default)]
    pub capabilities: Vec<ReviewTabCapability>,
}

/// One manifest file as the I/O layer read it: its text, or why it could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewTabPluginFile {
    pub path: String,
    pub contents: Result<String, String>,
}

/// Why a review-tab plugin was refused. Serialized as the wire `code`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ReviewTabErrorCode {
    Unreadable,
    InvalidJson,
    BlankField,
    InvalidId,
    InvalidVersion,
    TitleTooLong,
    DuplicateCapability,
    MissingCapability,
    DuplicateId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewTabManifestError {
    pub code: ReviewTabErrorCode,
    pub message: String,
}

impl ReviewTabManifestError {
    pub fn new(code: ReviewTabErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for ReviewTabManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ReviewTabManifestError {}

pub(crate) fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit())
        && id.len() <= MAX_REVIEW_TAB_ID
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether `id` may name a plugin directory under `.fluid/plugins/`. It is the same rule the manifest
/// uses, and it keeps path separators and dots out of the directory name.
pub fn is_valid_plugin_id(id: &str) -> bool {
    valid_id(id)
}

/// `MAJOR.MINOR.PATCH`, digits only.
pub(crate) fn valid_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

impl ReviewTabManifest {
    pub fn validate(&self) -> Result<(), ReviewTabManifestError> {
        use ReviewTabErrorCode as Code;
        for (field, value) in [
            ("id", &self.id),
            ("version", &self.version),
            ("title", &self.title),
        ] {
            if value.trim().is_empty() {
                return Err(ReviewTabManifestError::new(
                    Code::BlankField,
                    format!("{field} must not be blank"),
                ));
            }
        }
        if !valid_id(&self.id) {
            return Err(ReviewTabManifestError::new(
                Code::InvalidId,
                format!(
                    "id `{}` must be lowercase letters, digits and dashes, at most {MAX_REVIEW_TAB_ID} characters",
                    self.id
                ),
            ));
        }
        if !valid_version(&self.version) {
            return Err(ReviewTabManifestError::new(
                Code::InvalidVersion,
                format!("version `{}` must be MAJOR.MINOR.PATCH", self.version),
            ));
        }
        if self.title.chars().count() > MAX_REVIEW_TAB_TITLE {
            return Err(ReviewTabManifestError::new(
                Code::TitleTooLong,
                format!("title must be at most {MAX_REVIEW_TAB_TITLE} characters"),
            ));
        }
        let mut seen = HashSet::with_capacity(self.capabilities.len());
        if let Some(duplicate) = self.capabilities.iter().find(|item| !seen.insert(**item)) {
            return Err(ReviewTabManifestError::new(
                Code::DuplicateCapability,
                format!("capability `{duplicate}` is listed twice"),
            ));
        }
        let required = self.kind.required_capability();
        if !self.capabilities.contains(&required) {
            return Err(ReviewTabManifestError::new(
                Code::MissingCapability,
                format!("this kind of tab reads `{required}`; declare it in capabilities"),
            ));
        }
        Ok(())
    }
}

/// Parse and validate a manifest file's text. Never panics on hostile input.
pub fn parse_review_tab_manifest(text: &str) -> Result<ReviewTabManifest, ReviewTabManifestError> {
    let manifest: ReviewTabManifest = serde_json::from_str(text).map_err(|error| {
        ReviewTabManifestError::new(ReviewTabErrorCode::InvalidJson, error.to_string())
    })?;
    manifest.validate()?;
    Ok(manifest)
}
