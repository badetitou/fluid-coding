//! Tag providers (ADR-0070): the Analysis plugins that answer `<id>.tags.provide`. Their last good tags
//! are kept (and cached under `.fluid-coding/cache/tags/`); a run that fails keeps them and marks the
//! provider failed, so only that provider's concepts go stale.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use fluid_core::{
    AnalysisOutput, AnalysisRequest, AnalysisState, PluginKind, ProvidedSet, TAGS_PROVIDE_RESULT,
    TagDefinitions, TagProviderState, TagProviderStatus, parse_provided,
};
use fluid_index::CachedProvider;

use crate::{AppState, error::ApiError, time};

type ProviderCache = Arc<BTreeMap<String, CachedProvider>>;

fn memory() -> &'static Mutex<HashMap<PathBuf, ProviderCache>> {
    static MEMORY: OnceLock<Mutex<HashMap<PathBuf, ProviderCache>>> = OnceLock::new();
    MEMORY.get_or_init(Mutex::default)
}

fn remembered(root: &Path) -> Option<ProviderCache> {
    let memory = memory().lock().unwrap_or_else(|p| p.into_inner());
    memory.get(root).cloned()
}

/// The providers' last runs, read from disk once per process and project.
async fn cache_of(root: &Path) -> ProviderCache {
    if let Some(hit) = remembered(root) {
        return hit;
    }
    let path = root.to_path_buf();
    let loaded = tokio::task::spawn_blocking(move || fluid_index::read_provider_cache(&path))
        .await
        .unwrap_or_default();
    let loaded = Arc::new(loaded);
    let mut memory = memory().lock().unwrap_or_else(|p| p.into_inner());
    memory.entry(root.to_path_buf()).or_insert(loaded).clone()
}

/// Every provider's last good tags, for the resolver.
pub(crate) async fn provided_sets(root: &Path) -> Vec<ProvidedSet> {
    let cache = cache_of(root).await;
    cache.values().map(|c| c.set.clone()).collect()
}

/// The Analysis plugins that offer `tags.provide`, as `(id, label)`.
pub(crate) async fn provider_ids(state: &AppState) -> Vec<(String, String)> {
    let plugins = state.plugins().await;
    let registry = &plugins.registry;
    registry
        .manifests(PluginKind::Analysis)
        .filter(|manifest| {
            let wanted = format!("{}.{TAGS_PROVIDE_RESULT}", manifest.id);
            registry
                .analysis(&manifest.id)
                .is_some_and(|port| port.results().contains(&wanted))
        })
        .map(|manifest| (manifest.id.clone(), manifest.label.clone()))
        .collect()
}

fn status_of(
    id: &str,
    label: &str,
    defs: &TagDefinitions,
    cache: &BTreeMap<String, CachedProvider>,
) -> TagProviderStatus {
    let enabled = defs.provider_enabled(id);
    let last = cache.get(id);
    let state = match last {
        _ if !enabled => TagProviderState::Disabled,
        Some(run) if run.error.is_some() => TagProviderState::Failed,
        Some(run) if run.computed_at.is_some() => TagProviderState::Ok,
        _ => TagProviderState::Idle,
    };
    TagProviderStatus {
        id: id.to_string(),
        label: label.to_string(),
        enabled,
        state,
        computed_at: last.and_then(|run| run.computed_at),
        error: last.and_then(|run| run.error.clone()),
        entity_count: last.map_or(0, |run| {
            u32::try_from(run.set.entity_count()).unwrap_or(u32::MAX)
        }),
    }
}

pub(crate) async fn statuses(
    state: &AppState,
    root: &Path,
    defs: &TagDefinitions,
) -> Vec<TagProviderStatus> {
    let cache = cache_of(root).await;
    provider_ids(state)
        .await
        .iter()
        .map(|(id, label)| status_of(id, label, defs, &cache))
        .collect()
}

/// Asks provider `id` for its tags. A failed or unreadable answer keeps the previous tags and is recorded
/// on the provider; the call itself still succeeds, because the provider's state is the answer.
pub(crate) async fn recompute(
    state: &AppState,
    root: &Path,
    id: &str,
    defs: &TagDefinitions,
) -> Result<TagProviderStatus, ApiError> {
    let providers = provider_ids(state).await;
    let Some((_, label)) = providers.iter().find(|(known, _)| known == id) else {
        return Err(ApiError::not_found(format!("`{id}` does not provide tags")));
    };
    let plugins = state.plugins().await;
    let port = plugins.registry.analysis(id).ok_or_else(|| {
        ApiError::unavailable(format!("analysis `{id}` is not bound")).with_code("analysis_unbound")
    })?;
    let request = AnalysisRequest::new(&format!("{id}.{TAGS_PROVIDE_RESULT}"));
    let outcome = match port.run(request).await {
        Ok(AnalysisOutput::Plugin(result)) if result.state == AnalysisState::Ready => {
            parse_provided(id, &result.data).map_err(|error| error.message)
        }
        Ok(AnalysisOutput::Plugin(result)) => Err(format!("the analysis is {:?}", result.state)),
        Ok(_) => Err("the analysis returned an unexpected result".to_string()),
        Err(error) => Err(error.to_string()),
    };
    let mut next: BTreeMap<String, CachedProvider> = (*cache_of(root).await).clone();
    let mut run = next.remove(id).unwrap_or_default();
    match outcome {
        Ok(set) => {
            run = CachedProvider {
                set,
                computed_at: Some(time::now_unix()),
                error: None,
            };
        }
        Err(message) => {
            tracing::warn!(provider = id, %message, "tag provider failed; keeping its last tags");
            run.error = Some(message);
        }
    }
    next.insert(id.to_string(), run);
    let status = status_of(id, label, defs, &next);
    let (path, to_write) = (root.to_path_buf(), next.clone());
    tokio::task::spawn_blocking(move || fluid_index::write_provider_cache(&path, &to_write))
        .await
        .map_err(|error| ApiError::internal(format!("tag task stopped: {error}")))?
        .map_err(ApiError::from)?;
    memory()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(root.to_path_buf(), Arc::new(next));
    super::invalidate(root);
    Ok(status)
}
