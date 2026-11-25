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

/// Stable, readable id for a tag file. The hash keeps ids unique when two symbols share a name.
pub fn tag_id_for(target_key: &str, name: &str) -> String {
    format!("{}-{:016x}", slugify(name), stable_hash(target_key))
}

pub fn tag_file_path(id: &str) -> String {
    format!(".fluid/tags/{id}.json")
}

pub fn find_orphans<'a>(
    tags: &'a [TagAssignment],
    known_keys: &HashSet<String>,
) -> Vec<&'a TagAssignment> {
    tags.iter()
        .filter(|tag| tag.status != TagStatus::Rejected && tag.is_orphan(known_keys))
        .collect()
}

/// In-memory tag index. Persistence lives in the repository; this is the read model.
#[derive(Debug, Clone, Default)]
pub struct TagIndex {
    by_key: BTreeMap<String, TagAssignment>,
}

impl TagIndex {
    pub fn from_tags(tags: impl IntoIterator<Item = TagAssignment>) -> Self {
        let mut index = Self::default();
        for tag in tags {
            index.upsert(tag);
        }
        index
    }

    pub fn upsert(&mut self, tag: TagAssignment) -> Option<TagAssignment> {
        self.by_key.insert(tag.target.key.clone(), tag)
    }

    pub fn get(&self, key: &str) -> Option<&TagAssignment> {
        self.by_key.get(key)
    }

    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    pub fn values(&self) -> impl Iterator<Item = &TagAssignment> {
        self.by_key.values()
    }

    pub fn proposals(&self) -> impl Iterator<Item = &TagAssignment> {
        self.values()
            .filter(|tag| tag.status == TagStatus::Proposed)
    }

    pub fn orphans(&self, known_keys: &HashSet<String>) -> Vec<&TagAssignment> {
        self.values()
            .filter(|tag| tag.status != TagStatus::Rejected && tag.is_orphan(known_keys))
            .collect()
    }
}

pub fn stable_hash(value: &str) -> u64 {
    // FNV-1a: stable across builds and platforms, unlike DefaultHasher.
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn slugify(value: &str) -> String {
    let mut slug = String::with_capacity(value.len());
    let mut previous_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            previous_dash = false;
        } else if !previous_dash && !slug.is_empty() {
            slug.push('-');
            previous_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() { "tag".into() } else { slug }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(key: &str, name: &str) -> TagAssignment {
        TagAssignment {
            version: 1,
            id: tag_id_for(key, name),
            target: TagTarget {
                key: key.into(),
                kind: EntityKind::Class,
                name: name.into(),
                file: None,
            },
            tags: BTreeMap::from([("layer".into(), TagValue::One("business".into()))]),
            note: None,
            provenance: TagProvenance {
                by: TagAuthor::Human,
                author: Some("benoit".into()),
                model: None,
                at: "2026-11-25T10:00:00Z".into(),
                confidence: None,
            },
            status: TagStatus::Accepted,
        }
    }

    #[test]
    fn ids_are_stable_and_readable() {
        assert_eq!(
            tag_id_for("scip:TagStore", "TagStore"),
            tag_id_for("scip:TagStore", "TagStore")
        );
        assert!(tag_id_for("scip:TagStore", "TagStore").starts_with("tagstore-"));
        assert_ne!(tag_id_for("a", "TagStore"), tag_id_for("b", "TagStore"));
    }

    #[test]
    fn detects_orphans_but_ignores_rejected_tags() {
        let mut rejected = tag("old", "Old");
        rejected.reject();
        let tags = vec![tag("known", "Known"), tag("gone", "Gone"), rejected];
        let known = HashSet::from(["known".to_string()]);
        let orphans = find_orphans(&tags, &known);
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].target.key, "gone");
    }

    #[test]
    fn rejects_empty_keys_and_values() {
        let mut invalid = tag("", "Empty");
        assert_eq!(invalid.validate(), Err(TagError::EmptyKey));
        invalid.target.key = "k".into();
        invalid.target.name = " ".into();
        assert_eq!(invalid.validate(), Err(TagError::EmptyName));
        invalid.target.name = "Named".into();
        invalid
            .tags
            .insert("layer".into(), TagValue::One(" ".into()));
        assert_eq!(
            invalid.validate(),
            Err(TagError::EmptyValue("layer".into()))
        );
    }

    #[test]
    fn rejects_blank_entries_in_multi_values_and_blank_tag_names() {
        let mut invalid = tag("k", "K");
        invalid.tags.insert(
            "concern".into(),
            TagValue::Many(vec!["core".into(), " ".into()]),
        );
        assert_eq!(
            invalid.validate(),
            Err(TagError::EmptyValue("concern".into()))
        );

        let mut blank_name = tag("k", "K");
        blank_name
            .tags
            .insert(" ".into(), TagValue::One("core".into()));
        assert_eq!(blank_name.validate(), Err(TagError::EmptyKeyName));

        let mut empty_list = tag("k", "K");
        empty_list
            .tags
            .insert("concern".into(), TagValue::Many(Vec::new()));
        assert_eq!(
            empty_list.validate(),
            Err(TagError::EmptyValue("concern".into()))
        );
    }

    #[test]
    fn index_tracks_proposals() {
        let mut proposed = tag("proposed", "Proposed");
        proposed.status = TagStatus::Proposed;
        let index = TagIndex::from_tags([tag("accepted", "Accepted"), proposed]);
        assert_eq!(index.len(), 2);
        assert_eq!(index.proposals().count(), 1);
    }
}
