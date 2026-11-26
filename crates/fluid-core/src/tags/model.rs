use crate::model::EntityKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Tags are durable annotations stored in the repository under `.fluid/tags/`.
/// They are the human/agent layer on top of a provider's structural classification.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum TagValue {
    One(String),
    Many(Vec<String>),
}

impl TagValue {
    /// True when the value carries no usable text: a blank string, an empty list, or a list that
    /// contains a blank entry.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::One(value) => value.trim().is_empty(),
            Self::Many(values) => {
                values.is_empty() || values.iter().any(|value| value.trim().is_empty())
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TagTarget {
    /// Stable provider key: SCIP, Pharo `<package>/<Class>#<selector>`, or a file key.
    pub key: String,
    pub kind: EntityKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagProvenance {
    pub by: TagAuthor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TagAuthor {
    Human,
    Agent,
    Rule,
    Import,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TagStatus {
    #[default]
    Accepted,
    Proposed,
    Rejected,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagAssignment {
    #[serde(default = "default_version")]
    pub version: u32,
    pub id: String,
    pub target: TagTarget,
    #[serde(default)]
    pub tags: BTreeMap<String, TagValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub provenance: TagProvenance,
    #[serde(default)]
    pub status: TagStatus,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaxonomyKind {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub multi: bool,
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Taxonomy {
    #[serde(default = "default_version")]
    pub version: u32,
    pub kinds: Vec<TaxonomyKind>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TagError {
    #[error("a tag target needs a non-empty stable key")]
    EmptyKey,
    #[error("a tag target needs a non-empty name")]
    EmptyName,
    #[error("tag name must not be empty")]
    EmptyKeyName,
    #[error("tag `{0}` has an empty value")]
    EmptyValue(String),
}

impl TagAssignment {
    pub fn validate(&self) -> Result<(), TagError> {
        if self.target.key.trim().is_empty() {
            return Err(TagError::EmptyKey);
        }
        if self.target.name.trim().is_empty() {
            return Err(TagError::EmptyName);
        }
        if self.tags.keys().any(|key| key.trim().is_empty()) {
            return Err(TagError::EmptyKeyName);
        }
        if let Some((key, _)) = self.tags.iter().find(|(_, value)| value.is_empty()) {
            return Err(TagError::EmptyValue(key.clone()));
        }
        Ok(())
    }

    pub fn accept(&mut self) {
        self.status = TagStatus::Accepted;
    }

    pub fn reject(&mut self) {
        self.status = TagStatus::Rejected;
    }

    pub fn is_orphan(&self, known_keys: &HashSet<String>) -> bool {
        !known_keys.contains(&self.target.key)
    }
}
