//! Request and response bodies of `/api/tags/*` (ADR-0070). The routes in `fluid-server` only move these.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    CrateMember, ProvidedSet, Tag, TagConcept, TagDefinitions, TagError, TagKind,
    TagProviderStatus, TagRef, TagRuleSpec, generated_tags,
};

/// A plugin that declared `consumes: ["tags"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagConsumer {
    pub id: String,
    pub label: String,
    pub enabled: bool,
}

/// Everything the Tags page lists: the stored definitions and the tags computed around them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagCatalog {
    pub definitions: TagDefinitions,
    /// Tags of the concepts that have a generator, one per workspace member. Read-only.
    pub generated_tags: Vec<Tag>,
    /// Concepts and tags of every provider, enabled or not. Read-only.
    pub provided_concepts: Vec<TagConcept>,
    pub provided_tags: Vec<Tag>,
    pub providers: Vec<TagProviderStatus>,
    pub consumers: Vec<TagConsumer>,
    /// Workspace member names, for the crate rule's hint and the generator.
    pub crates: Vec<String>,
}

/// Builds the catalog from what the server read; pure.
pub fn build_catalog(
    definitions: TagDefinitions,
    provided: &[ProvidedSet],
    providers: Vec<TagProviderStatus>,
    consumers: Vec<TagConsumer>,
    members: &[CrateMember],
) -> TagCatalog {
    TagCatalog {
        generated_tags: definitions
            .concepts
            .iter()
            .flat_map(|c| generated_tags(c, members))
            .collect(),
        provided_concepts: provided.iter().flat_map(|s| s.concepts.clone()).collect(),
        provided_tags: provided.iter().flat_map(|s| s.tags.clone()).collect(),
        crates: members.iter().map(|m| m.name.clone()).collect(),
        definitions,
        providers,
        consumers,
    }
}

/// `POST /api/tags/resolve`: the tags of these entity keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagResolveRequest {
    pub keys: Vec<String>,
}

/// Entity key to its tags; a key the Model does not know has no entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagResolveResponse {
    pub generation: String,
    pub tags: BTreeMap<String, Vec<TagRef>>,
}

/// `POST /api/tags/preview`: one rule, as typed, against the concept's scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagPreviewRequest {
    pub spec: TagRuleSpec,
    pub scope: Vec<TagKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagAssignmentAction {
    /// Put the tag on the entity by hand.
    Assign,
    Unassign,
    /// The entity, and so its members, do not carry the tag.
    Exclude,
    Include,
}

/// `POST /api/tags/assignments`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagAssignmentRequest {
    pub action: TagAssignmentAction,
    pub tag_id: String,
    pub entity: String,
}

/// `POST /api/tags/adopt`: snapshot a provided tag into an editable tag of `concept_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagAdoptRequest {
    pub tag_id: String,
    pub concept_id: String,
}

/// `PUT /api/tags/providers/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagProviderUpdate {
    pub enabled: bool,
}

/// The body of a refused `PUT /api/tags`: every problem, so the page can mark each one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagInvalid {
    pub error: String,
    pub code: String,
    pub errors: Vec<TagError>,
}

impl TagInvalid {
    pub fn new(errors: Vec<TagError>) -> Self {
        Self {
            error: format!("{} problem(s) in the tag definitions", errors.len()),
            code: "tags_invalid".into(),
            errors,
        }
    }
}
