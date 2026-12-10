//! Tags a plugin provides through its analysis result `tags.provide` (ADR-0070): namespaced by plugin id,
//! read-only, and adoptable into an editable copy.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    Tag, TagAssignment, TagConcept, TagError, TagErrorCode, TagKind, TagMode, valid_color,
};

/// The result name (after the plugin id) of the analysis that provides tags.
pub const TAGS_PROVIDE_RESULT: &str = "tags.provide";

/// Rows and entities one provider may return; a bigger answer is refused, not truncated silently.
pub const MAX_PROVIDED_TAGS: usize = 1_000;
pub const MAX_PROVIDED_ENTITIES: usize = 200_000;

/// One row of the `tags.provide` data: a tag, the concept it belongs to and the entity keys it covers.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    concept: String,
    #[serde(default)]
    concept_name: Option<String>,
    #[serde(default)]
    concept_description: String,
    #[serde(default)]
    scope: Option<Vec<TagKind>>,
    #[serde(default)]
    mode: Option<TagMode>,
    tag: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    pattern: Option<u8>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    entities: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Data {
    provided: Vec<Row>,
}

/// One provider's tags, namespaced: concept `<plugin>:<concept>`, tag `<plugin>:<concept>/<tag>`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProvidedSet {
    pub provider: String,
    pub concepts: Vec<TagConcept>,
    pub tags: Vec<Tag>,
    /// Tag id to the entity keys it covers.
    pub entities: BTreeMap<String, Vec<String>>,
}

impl ProvidedSet {
    pub fn entity_count(&self) -> usize {
        let mut all: Vec<&String> = self.entities.values().flatten().collect();
        all.sort();
        all.dedup();
        all.len()
    }
}

fn slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn refuse(message: String) -> TagError {
    TagError::new(TagErrorCode::InvalidProvided, message)
}

/// Reads the `data` of a `tags.provide` result. Invalid data is a typed error: the caller keeps the
/// provider's previous tags and reports it failed.
pub fn parse_provided(provider: &str, data: &Value) -> Result<ProvidedSet, TagError> {
    let parsed: Data = serde_json::from_value(data.clone())
        .map_err(|error| refuse(format!("`{TAGS_PROVIDE_RESULT}` data is invalid: {error}")))?;
    if parsed.provided.len() > MAX_PROVIDED_TAGS {
        return Err(refuse(format!(
            "`{TAGS_PROVIDE_RESULT}` returned more than {MAX_PROVIDED_TAGS} tags"
        )));
    }
    let mut set = ProvidedSet {
        provider: provider.to_string(),
        ..ProvidedSet::default()
    };
    let mut total = 0usize;
    for (i, row) in parsed.provided.into_iter().enumerate() {
        if !slug(&row.concept) || !slug(&row.tag) {
            return Err(refuse(format!(
                "tag {} has an invalid concept or tag id (letters, digits, `-`, `_`, `.`)",
                i + 1
            )));
        }
        let concept_id = format!("{provider}:{}", row.concept);
        let tag_id = format!("{concept_id}/{}", row.tag);
        if set.tags.iter().any(|t| t.id == tag_id) {
            return Err(refuse(format!("tag `{tag_id}` is provided twice")));
        }
        total += row.entities.len();
        if total > MAX_PROVIDED_ENTITIES {
            return Err(refuse(format!(
                "`{TAGS_PROVIDE_RESULT}` covers more than {MAX_PROVIDED_ENTITIES} entities"
            )));
        }
        if !set.concepts.iter().any(|c| c.id == concept_id) {
            let scope = row.scope.clone().filter(|s| !s.is_empty());
            set.concepts.push(TagConcept {
                id: concept_id.clone(),
                name: row
                    .concept_name
                    .clone()
                    .unwrap_or_else(|| row.concept.clone()),
                description: row.concept_description.clone(),
                scope: scope.unwrap_or_else(|| TagKind::ALL.to_vec()),
                mode: row.mode.unwrap_or(TagMode::Multi),
                generator: None,
                source: Some(provider.to_string()),
            });
        }
        let color = row
            .color
            .filter(|c| valid_color(c))
            .unwrap_or_else(|| format!("h{}", i % 10));
        set.tags.push(Tag {
            id: tag_id.clone(),
            concept_id,
            name: row.name.unwrap_or_else(|| row.tag.clone()),
            color,
            pattern: row.pattern.filter(|p| *p < 6).unwrap_or((i % 6) as u8),
            description: row.description,
            rules: Vec::new(),
            source: Some(provider.to_string()),
            generated: false,
        });
        set.entities.insert(tag_id, row.entities);
    }
    Ok(set)
}

/// A provider's state on the Tags page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagProviderState {
    /// Computed and current.
    Ok,
    /// The last run failed; the tags of the last good run are still applied.
    Failed,
    /// Switched off: its tags are listed but not applied.
    Disabled,
    /// Enabled and not computed yet.
    Idle,
}

/// Wire status of one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagProviderStatus {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub state: TagProviderState,
    /// Unix seconds of the last good run.
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub computed_at: Option<u64>,
    pub error: Option<String>,
    pub entity_count: u32,
}

/// Snapshots a provided tag into an editable tag of `concept_id`: a copy with no rule, and one manual
/// assignment per entity the provider covered.
pub fn adopt_provided(
    set: &ProvidedSet,
    provided_tag: &str,
    concept_id: &str,
    new_tag_id: &str,
) -> Result<(Tag, Vec<TagAssignment>), TagError> {
    let source = set
        .tags
        .iter()
        .find(|t| t.id == provided_tag)
        .ok_or_else(|| {
            TagError::new(TagErrorCode::UnknownTag, "No such provided tag").on(provided_tag)
        })?;
    let tag = Tag {
        id: new_tag_id.to_string(),
        concept_id: concept_id.to_string(),
        source: None,
        generated: false,
        rules: Vec::new(),
        ..source.clone()
    };
    let assignments = set
        .entities
        .get(provided_tag)
        .into_iter()
        .flatten()
        .map(|entity| TagAssignment {
            tag_id: new_tag_id.to_string(),
            entity: entity.clone(),
        })
        .collect();
    Ok((tag, assignments))
}
