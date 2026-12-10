//! Where the architectural map reads tags from (ADR-0081).
//!
//! The map asks a [`TagSource`] for the tags assigned to entity keys and never computes a tag itself.
//! The project tag service (concepts, definitions, rules, `POST /api/tags/resolve`) is built elsewhere;
//! until it lands, [`CrateTagSource`] answers the one tag every workspace crate can have for free. To
//! plug the real service in, implement [`TagSource`] over it and pass it where `CrateTagSource` is
//! built (`fluid-server/src/tags_map_service.rs`); nothing else changes.

use std::collections::HashMap;

use fluid_core::{TagOrigin, TagRef};

/// Prefix of the key of a synthetic crate node (`crate:model-core`), also the id of its tag.
pub const CRATE_PREFIX: &str = "crate:";

/// The concept of the crate tag.
pub const CRATE_CONCEPT: &str = "crate";

/// Tags assigned to entities. Inheritance down the containment tree is the map's business: a source
/// answers what is assigned to the key itself (`own`, `rule` or `provided`), never `inherited`.
pub trait TagSource {
    /// For each key that has tags, its tags. A key without tags is absent from the answer.
    fn resolve(&self, keys: &[&str]) -> HashMap<String, Vec<TagRef>>;

    /// Whether the map adds the tags of a node's containers as `inherited`. A source that already
    /// resolves inheritance and exclusions (the project tag service) answers `false`, so an excluded
    /// tag is not given back by the container.
    fn inherits(&self) -> bool {
        true
    }
}

/// Temporary source: a workspace crate carries its own `crate:<name>` tag, so every entity inside it
/// reads the tag as inherited. Equivalent to deriving the crate tag from the file path of each entity.
#[derive(Debug, Default, Clone, Copy)]
pub struct CrateTagSource;

impl TagSource for CrateTagSource {
    fn resolve(&self, keys: &[&str]) -> HashMap<String, Vec<TagRef>> {
        keys.iter()
            .filter(|key| key.starts_with(CRATE_PREFIX))
            .map(|key| {
                let tag = TagRef {
                    tag_id: (*key).to_string(),
                    concept_id: CRATE_CONCEPT.to_string(),
                    origin: TagOrigin::Own,
                };
                ((*key).to_string(), vec![tag])
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_crate_keys_carry_the_crate_tag() {
        let tags = CrateTagSource.resolve(&["crate:model-core", "model rust . . src/a.rs"]);
        assert_eq!(tags.len(), 1);
        let tag = &tags["crate:model-core"][0];
        assert_eq!(tag.tag_id, "crate:model-core");
        assert_eq!(tag.concept_id, "crate");
        assert_eq!(tag.origin, TagOrigin::Own);
    }
}
