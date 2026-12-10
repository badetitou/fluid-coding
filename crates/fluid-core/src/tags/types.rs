//! Wire and stored types of the tag manager (ADR-0070). `.fluid/tags.json` is a [`TagDefinitions`].

use serde::{Deserialize, Serialize};

/// Format version of `.fluid/tags.json`.
pub const TAG_DEFINITIONS_VERSION: u32 = 1;

/// The entity kinds a concept can apply to. The Model's finer kinds map onto these in `fluid-index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagKind {
    Crate,
    Module,
    Type,
    Function,
}

impl TagKind {
    pub const ALL: [TagKind; 4] = [Self::Crate, Self::Module, Self::Type, Self::Function];
}

/// How many tags of one concept an entity may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagMode {
    Exclusive,
    Multi,
}

/// Where a tag on an entity comes from. `own` is a manual assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagOrigin {
    Own,
    Inherited,
    Rule,
    Provided,
}

/// "Generate one tag per workspace member"; the tags are computed and read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagGenerator {
    /// Tag name template; `{crate}` is the member name.
    pub template: String,
}

/// A dimension: Layer, Crate, Ownership.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagConcept {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The entity kinds the concept applies to; never empty.
    pub scope: Vec<TagKind>,
    pub mode: TagMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<TagGenerator>,
    /// The providing plugin id; absent for the user's own concepts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// One tag of one concept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Tag {
    pub id: String,
    pub concept_id: String,
    pub name: String,
    /// A palette name (`domain`, `language`, ...) or `h0` to `h9`.
    pub color: String,
    /// Pattern cue index, 0 to 5, so colour is never the only signal.
    pub pattern: u8,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub rules: Vec<TagRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Computed by a concept's generator; read-only and never stored.
    #[serde(default)]
    pub generated: bool,
}

/// Which relation a relation rule follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagRelation {
    DependsOn,
    CalledBy,
}

/// What a rule matches on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum TagRuleSpec {
    /// A glob over workspace member names.
    Crate {
        pattern: String,
    },
    /// A glob over the entity's file path.
    Path {
        pattern: String,
    },
    /// A regular expression over the entity's simple name.
    Name {
        pattern: String,
    },
    Kind {
        kind: TagKind,
    },
    /// Entities related to a crate or an entity key.
    Relation {
        relation: TagRelation,
        target: String,
    },
}

/// One automatic rule of a tag. Rules are evaluated in list order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagRule {
    pub id: String,
    pub enabled: bool,
    pub spec: TagRuleSpec,
}

/// A manual assignment or an exclusion: `tag_id` on the entity with this Model key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagAssignment {
    pub tag_id: String,
    pub entity: String,
}

/// Whether a provider's tags apply.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagProviderSetting {
    pub id: String,
    pub enabled: bool,
}

/// The content of `.fluid/tags.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagDefinitions {
    pub version: u32,
    #[serde(default)]
    pub concepts: Vec<TagConcept>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub assignments: Vec<TagAssignment>,
    #[serde(default)]
    pub exclusions: Vec<TagAssignment>,
    #[serde(default)]
    pub providers: Vec<TagProviderSetting>,
}

impl Default for TagDefinitions {
    fn default() -> Self {
        Self {
            version: TAG_DEFINITIONS_VERSION,
            concepts: Vec::new(),
            tags: Vec::new(),
            assignments: Vec::new(),
            exclusions: Vec::new(),
            providers: Vec::new(),
        }
    }
}

impl TagDefinitions {
    /// Providers are enabled until a setting says otherwise.
    pub fn provider_enabled(&self, id: &str) -> bool {
        self.providers
            .iter()
            .find(|setting| setting.id == id)
            .is_none_or(|setting| setting.enabled)
    }
}

/// A tag on an entity, and why. The shared type other code reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TagRef {
    pub tag_id: String,
    pub concept_id: String,
    pub origin: TagOrigin,
}
