//! The tag manager's server side (ADR-0070): the definitions file, the resolved tags of the current Model
//! generation and the providers. Routes (`routes/tags*.rs`) only move wire types; the rules are in
//! `fluid_core::tags`, the files in `fluid_index`.

mod providers;
mod store;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use fluid_core::{ProvidedSet, TagDefinitions, TagFacts, TagInput, TagResolution, resolve_all};

pub(crate) use providers::{provided_sets, provider_ids, recompute, statuses};
pub(crate) use store::{Refusal, mutate_defs, project_root, read_defs, replace_defs};

use crate::{
    error::ApiError,
    model_service::{ModelService, Snapshot},
};

/// Everything resolved for one Model generation.
pub(crate) struct Computed {
    pub(crate) generation: String,
    pub(crate) facts: Arc<TagFacts>,
    pub(crate) defs: TagDefinitions,
    pub(crate) provided: Vec<ProvidedSet>,
    pub(crate) resolution: TagResolution,
}

impl Computed {
    pub(crate) fn input(&self) -> TagInput<'_> {
        TagInput {
            defs: &self.defs,
            provided: &self.provided,
            facts: &self.facts,
        }
    }
}

struct Entry {
    generation: String,
    facts: Arc<TagFacts>,
    computed: Option<Arc<Computed>>,
}

fn cache() -> &'static Mutex<HashMap<PathBuf, Entry>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, Entry>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

fn locked() -> std::sync::MutexGuard<'static, HashMap<PathBuf, Entry>> {
    cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Drops the resolution of `root`; the next question recomputes it. The entity facts stay: they only
/// depend on the Model generation.
pub(crate) fn invalidate(root: &Path) {
    if let Some(entry) = locked().get_mut(root) {
        entry.computed = None;
    }
}

fn cached(root: &Path, generation: &str) -> Option<Arc<Computed>> {
    let cache = locked();
    let entry = cache.get(root)?;
    (entry.generation == generation)
        .then(|| entry.computed.clone())
        .flatten()
}

/// The tags of every entity of the current Model generation, computed once per (generation, edit).
/// A Model that is not ready is a typed refusal: there is nothing to resolve against.
pub(crate) async fn computed(model: &ModelService, root: &Path) -> Result<Arc<Computed>, ApiError> {
    let (generation, index) = match model.snapshot().await {
        Snapshot::Ready { generation, index } => (generation, index),
        Snapshot::Indexing { .. } => {
            return Err(
                ApiError::conflict("the Model is still indexing").with_code("model_indexing")
            );
        }
        Snapshot::Failed(status) => {
            return Err(ApiError::unavailable(
                status
                    .error
                    .unwrap_or_else(|| "the Model failed to build".into()),
            )
            .with_code("model_failed"));
        }
    };
    if let Some(hit) = cached(root, &generation) {
        return Ok(hit);
    }
    let defs = read_defs(root).await?;
    let provided = providers::provided_sets(root).await;
    let known = locked()
        .get(root)
        .filter(|entry| entry.generation == generation)
        .map(|entry| entry.facts.clone());
    let root_owned = root.to_path_buf();
    let generation_owned = generation.clone();
    let computed = tokio::task::spawn_blocking(move || {
        let facts = known.unwrap_or_else(|| {
            let guard = index
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let members = fluid_index::workspace_members(guard.root());
            Arc::new(fluid_index::tag_facts(guard.model(), &members))
        });
        let input = TagInput {
            defs: &defs,
            provided: &provided,
            facts: &facts,
        };
        let resolution = resolve_all(&input);
        let computed = Arc::new(Computed {
            generation: generation_owned,
            facts,
            defs,
            provided,
            resolution,
        });
        let mut cache = locked();
        cache.insert(
            root_owned,
            Entry {
                generation: computed.generation.clone(),
                facts: computed.facts.clone(),
                computed: Some(computed.clone()),
            },
        );
        computed
    })
    .await
    .map_err(|error| ApiError::internal(format!("tag resolution stopped: {error}")))?;
    Ok(computed)
}
