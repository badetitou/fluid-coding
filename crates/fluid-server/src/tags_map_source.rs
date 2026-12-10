//! The map's tags are the project's resolved tags (ADR-0070, ADR-0081): the same resolution
//! `POST /api/tags/resolve` answers, over `.fluid/tags.json` and the Model facts of the generation.
//!
//! Container inheritance, exclusions, rules, manual assignments and provided tags are already in the
//! resolution, so this source reports `inherits() == false`: the map must not add a container's tag back
//! to an entity that excluded it. A synthetic crate box (`crate:<name>`) reads the tags of the crate
//! entity of the Model.

use std::{collections::HashMap, path::Path, sync::Arc};

use fluid_core::{TagKind, TagRef};
use fluid_index::{CRATE_PREFIX, TagSource};

use crate::{
    model_service::ModelService,
    tags::{self, Computed},
};

/// Tags of one Model generation, resolved.
pub(crate) struct ResolvedTags(Arc<Computed>);

/// No tags: the store or the Model is not usable. The map still answers, without tags.
pub(crate) struct NoTags;

impl TagSource for NoTags {
    fn resolve(&self, _keys: &[&str]) -> HashMap<String, Vec<TagRef>> {
        HashMap::new()
    }
}

/// The tag source of `root`'s project. A refusal (the Model is not ready, the file is unreadable or
/// invalid) is logged and answers no tags: the map is a view, it must not fail on the tag file.
pub(crate) async fn source_for(
    model: &ModelService,
    root: Option<&Path>,
) -> Box<dyn TagSource + Send + Sync> {
    let Some(root) = root else {
        tracing::debug!("tags map: no project root, drawing without tags");
        return Box::new(NoTags);
    };
    match tags::computed(model, root).await {
        Ok(computed) => Box::new(ResolvedTags(computed)),
        Err(error) => {
            tracing::warn!(?error, "tags map: tags unavailable, drawing without tags");
            Box::new(NoTags)
        }
    }
}

fn normalized(name: &str) -> String {
    name.replace('-', "_")
}

impl ResolvedTags {
    /// Model key of each crate entity by normalized name, built only when a crate box is asked for.
    fn crate_entities(&self) -> HashMap<String, &str> {
        self.0
            .facts
            .entities
            .iter()
            .filter(|entity| entity.kind == TagKind::Crate)
            .map(|entity| (normalized(&entity.name), entity.key.as_str()))
            .collect()
    }
}

impl TagSource for ResolvedTags {
    fn resolve(&self, keys: &[&str]) -> HashMap<String, Vec<TagRef>> {
        let resolution = &self.0.resolution;
        let mut crates: Option<HashMap<String, &str>> = None;
        let mut found = HashMap::new();
        for key in keys {
            let lookup = match key.strip_prefix(CRATE_PREFIX) {
                Some(rest) => {
                    let name = rest.split('@').next().unwrap_or(rest);
                    let table = crates.get_or_insert_with(|| self.crate_entities());
                    table.get(&normalized(name)).copied().unwrap_or(key)
                }
                None => key,
            };
            let tags = resolution.tags_of(lookup);
            if !tags.is_empty() {
                found.insert((*key).to_string(), tags.to_vec());
            }
        }
        found
    }

    fn inherits(&self) -> bool {
        false
    }
}
