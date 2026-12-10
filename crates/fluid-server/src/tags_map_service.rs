//! The `tags` Analysis plugin and its one result, `tags.map` (ADR-0081): the architectural map.
//!
//! The containment tree and its lifted relations are built once per Model generation and kept; the
//! diff of the review is counted once per generation and base. A request only reads them, so it costs
//! the size of the map. A Model that is still indexing or failed answers a typed state, like Structure.

use std::{collections::HashMap, sync::Arc};

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest,
    CURRENT_CONTRACT_VERSION, PluginConsumes, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginRuntime, StructureProblem, StructureState, TagsMapRequest,
    TagsMapResponse, analysis_result as result,
};
use fluid_index::{ChangeCounts, MapGraph, structure_header, tags_map_answer, tags_map_changes};
use tokio::sync::Mutex;

use crate::{
    model_service::{ModelService, Shared, Snapshot},
    tags_map_source::source_for,
};

/// Id of the built-in map plugin.
pub(crate) const TAGS_PLUGIN_ID: &str = "tags";

pub(crate) fn tags_manifest() -> PluginManifest {
    PluginManifest {
        id: TAGS_PLUGIN_ID.into(),
        label: "Architectural map".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["map".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "fluid-index".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        consumes: vec![PluginConsumes::Tags],
        inspect: None,
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

#[derive(Default)]
struct Cache {
    generation: String,
    graph: Option<Arc<MapGraph>>,
    languages: Vec<String>,
    changes: HashMap<String, Arc<ChangeCounts>>,
}

/// The `tags` analysis over the served Model.
pub(crate) struct TagsMapPlugin {
    model: Arc<ModelService>,
    cache: Mutex<Cache>,
}

impl TagsMapPlugin {
    pub(crate) fn new(model: Arc<ModelService>) -> Self {
        Self {
            model,
            cache: Mutex::default(),
        }
    }

    fn header_only(
        state: StructureState,
        generation: &str,
        problem: Option<StructureProblem>,
    ) -> TagsMapResponse {
        TagsMapResponse {
            header: structure_header(state, generation, Vec::new(), problem),
            map: None,
        }
    }

    /// The tree of the current generation and the diff counts against `base`, computed once.
    async fn ready(
        &self,
        generation: &str,
        index: Shared,
        base: Option<String>,
    ) -> Option<(Arc<MapGraph>, Arc<ChangeCounts>, Vec<String>)> {
        {
            let cache = self.cache.lock().await;
            if cache.generation == generation
                && let Some(graph) = &cache.graph
                && let Some(changes) = cache.changes.get(base.as_deref().unwrap_or("HEAD"))
            {
                return Some((graph.clone(), changes.clone(), cache.languages.clone()));
            }
        }
        let known = {
            let cache = self.cache.lock().await;
            (cache.generation == generation)
                .then(|| cache.graph.clone())
                .flatten()
        };
        let (wanted, key) = (generation.to_string(), base.clone());
        let computed = tokio::task::spawn_blocking(move || {
            let index = index.lock().ok()?;
            let graph =
                known.unwrap_or_else(|| Arc::new(MapGraph::build(index.model(), index.root())));
            let changes = Arc::new(tags_map_changes(&index, &graph, key.as_deref()));
            let languages = index.status(&wanted, None).languages;
            Some((graph, changes, languages))
        })
        .await;
        let Ok(Some((graph, changes, languages))) = computed else {
            tracing::error!(generation, "tags map task stopped");
            return None;
        };
        let mut cache = self.cache.lock().await;
        if cache.generation != generation {
            *cache = Cache {
                generation: generation.to_string(),
                ..Cache::default()
            };
        }
        cache.graph = Some(graph.clone());
        cache.languages.clone_from(&languages);
        cache
            .changes
            .insert(base.unwrap_or_else(|| "HEAD".into()), changes.clone());
        Some((graph, changes, languages))
    }

    async fn map(&self, request: TagsMapRequest, base: Option<String>) -> TagsMapResponse {
        let (generation, index) = match self.model.snapshot().await {
            Snapshot::Indexing { generation } => {
                return Self::header_only(StructureState::Indexing, &generation, None);
            }
            Snapshot::Failed(status) => {
                let problem = StructureProblem {
                    code: status.error_code.unwrap_or_else(|| "model_failed".into()),
                    message: status.error.unwrap_or_default(),
                };
                return Self::header_only(
                    StructureState::Failed,
                    &status.generation,
                    Some(problem),
                );
            }
            Snapshot::Ready { generation, index } => (generation, index),
        };
        let Some((graph, changes, languages)) = self.ready(&generation, index, base).await else {
            let problem = StructureProblem {
                code: "tags_map_stopped".into(),
                message: "the map analysis stopped before it finished".into(),
            };
            return Self::header_only(StructureState::Failed, &generation, Some(problem));
        };
        // Resolved per request: the resolution is cached per (generation, tag edit), so a change to
        // the tag definitions shows on the next map without touching the graph cache above.
        let root = self.model.tags_root();
        let source = source_for(&self.model, root.as_deref()).await;
        tags_map_answer(
            &graph,
            &request,
            &changes,
            source.as_ref(),
            &generation,
            languages,
        )
    }
}

impl AnalysisPort for TagsMapPlugin {
    fn manifest(&self) -> PluginManifest {
        tags_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::TAGS_MAP.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result != result::TAGS_MAP {
                return Err(AnalysisError::UnknownResult {
                    plugin: TAGS_PLUGIN_ID.into(),
                    result: request.result,
                });
            }
            let params = request
                .params
                .ok_or_else(|| AnalysisError::InvalidRequest {
                    message: "`tags.map` takes a JSON body: { roots, expanded, mode }".into(),
                })?;
            let wanted: TagsMapRequest =
                serde_json::from_value(params).map_err(|error| AnalysisError::InvalidRequest {
                    message: format!("`tags.map` body is not valid: {error}"),
                })?;
            Ok(AnalysisOutput::TagsMap(Box::new(
                self.map(wanted, request.base).await,
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_a_project_the_map_is_a_typed_failed_state() {
        let plugin = TagsMapPlugin::new(Arc::new(ModelService::default()));
        let request = AnalysisRequest::new(result::TAGS_MAP)
            .with_params(Some(serde_json::json!({ "mode": "containment" })));
        let output = plugin.run(request).await.expect("an answer");
        assert_eq!(output.state(), fluid_core::AnalysisState::Failed);
    }

    #[tokio::test]
    async fn a_missing_or_invalid_body_is_refused_not_answered() {
        let plugin = TagsMapPlugin::new(Arc::new(ModelService::default()));
        let none = plugin.run(AnalysisRequest::new(result::TAGS_MAP)).await;
        assert!(matches!(none, Err(AnalysisError::InvalidRequest { .. })));
        let bad = AnalysisRequest::new(result::TAGS_MAP)
            .with_params(Some(serde_json::json!({ "mode": "sideways" })));
        assert!(matches!(
            plugin.run(bad).await,
            Err(AnalysisError::InvalidRequest { .. })
        ));
    }

    #[tokio::test]
    async fn another_result_is_unknown() {
        let plugin = TagsMapPlugin::new(Arc::new(ModelService::default()));
        let other = plugin.run(AnalysisRequest::new("tags.nope")).await;
        assert!(matches!(other, Err(AnalysisError::UnknownResult { .. })));
    }
}
