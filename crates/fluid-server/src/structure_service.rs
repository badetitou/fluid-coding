//! The Structure analysis plugin over the served Model (ADR-0063 R3).
//!
//! One cache slot, keyed by the Model generation: the matrix and graph are computed once per
//! generation from the same `Model` `ModelService` holds, and the impact once per generation and base.
//! A Model that is still indexing or failed answers a typed state instead of an error.

use std::{collections::HashMap, path::PathBuf, sync::Arc};

use fluid_core::{
    StructureGraphResponse, StructureHeader, StructureImpactResponse, StructureMatrixResponse,
    StructureProblem, StructureState,
};
use fluid_index::{ChangeSet, StructureAnalysis, read_plugin_settings, structure_header};
use tokio::sync::{Mutex, RwLock};

use crate::{
    AppState,
    model_service::{ModelService, Shared, Snapshot},
};

#[derive(Default)]
pub(crate) struct StructureService {
    cache: Mutex<Cache>,
    /// The workspace whose `.fluid/plugins.json` holds the show-all choice. `None` keeps the caps.
    settings_root: RwLock<Option<PathBuf>>,
}

#[derive(Default)]
struct Cache {
    generation: String,
    /// The graph mode the cached analysis was computed in.
    show_all_nodes: bool,
    analysis: Option<Arc<StructureAnalysis>>,
    impacts: HashMap<String, Arc<StructureImpactResponse>>,
}

/// A ready analysis with the Model it came from, or the header that explains why not.
struct Ready {
    generation: String,
    index: Shared,
    analysis: Arc<StructureAnalysis>,
}

fn poisoned(generation: &str) -> StructureHeader {
    structure_header(
        StructureState::Failed,
        generation,
        Vec::new(),
        Some(StructureProblem {
            code: "structure_analysis_stopped".into(),
            message: "the Structure analysis stopped before it finished".into(),
        }),
    )
}

impl StructureService {
    /// Points Structure at the workspace whose settings hold the show-all choice; `None` keeps the caps.
    pub(crate) async fn follow(&self, workspace: Option<PathBuf>) {
        *self.settings_root.write().await = workspace;
    }

    /// The project's show-all choice, read from `.fluid/plugins.json` on every request, so a change
    /// takes effect at the next answer. An unreadable file keeps the caps and is logged.
    async fn show_all_nodes(&self) -> bool {
        let Some(root) = self.settings_root.read().await.clone() else {
            return false;
        };
        match tokio::task::spawn_blocking(move || read_plugin_settings(&root)).await {
            Ok(Ok(settings)) => settings.show_all_nodes(),
            Ok(Err(error)) => {
                tracing::warn!(message = %error.message, "structure show-all setting unreadable; keeping the cap");
                false
            }
            Err(error) => {
                tracing::error!(%error, "structure show-all setting read stopped; keeping the cap");
                false
            }
        }
    }

    async fn ready(&self, model: &ModelService) -> Result<Ready, Box<StructureHeader>> {
        let (generation, index) = match model.snapshot().await {
            Snapshot::Indexing { generation } => {
                return Err(Box::new(structure_header(
                    StructureState::Indexing,
                    &generation,
                    Vec::new(),
                    None,
                )));
            }
            Snapshot::Failed(status) => {
                let problem = StructureProblem {
                    code: status.error_code.unwrap_or_else(|| "model_failed".into()),
                    message: status.error.unwrap_or_default(),
                };
                return Err(Box::new(structure_header(
                    StructureState::Failed,
                    &status.generation,
                    status.languages,
                    Some(problem),
                )));
            }
            Snapshot::Ready { generation, index } => (generation, index),
        };
        let show_all = self.show_all_nodes().await;
        {
            let cache = self.cache.lock().await;
            if cache.generation == generation
                && cache.show_all_nodes == show_all
                && let Some(analysis) = &cache.analysis
            {
                return Ok(Ready {
                    generation,
                    index,
                    analysis: analysis.clone(),
                });
            }
        }
        let (wanted, shared) = (generation.clone(), index.clone());
        let computed = tokio::task::spawn_blocking(move || {
            let index = shared.lock().ok()?;
            Some(StructureAnalysis::compute(&index, &wanted, show_all))
        })
        .await;
        let Ok(Some(analysis)) = computed else {
            tracing::error!(generation, "structure analysis task stopped");
            return Err(Box::new(poisoned(&generation)));
        };
        let analysis = Arc::new(analysis);
        let mut cache = self.cache.lock().await;
        *cache = Cache {
            generation: generation.clone(),
            show_all_nodes: show_all,
            analysis: Some(analysis.clone()),
            impacts: HashMap::new(),
        };
        Ok(Ready {
            generation,
            index,
            analysis,
        })
    }

    /// The `placement` inspect section of `key` (ADR-0067): the cell Structure placed it in.
    pub(crate) async fn inspect_placement(
        &self,
        model: &ModelService,
        request: fluid_core::InspectSectionRequest,
    ) -> fluid_core::InspectSectionAnswer {
        use fluid_core::{InspectSectionAnswer as Answer, InspectSectionState as State};
        let analysis = match self.ready(model).await {
            Ok(ready) if ready.generation == request.generation => ready.analysis,
            Ok(_) => {
                return Answer::refused(State::Failed, "model_changed", "the Model was rebuilt");
            }
            Err(header) => {
                let code = header
                    .problem
                    .map_or("structure_not_ready".into(), |p| p.code);
                return Answer::refused(State::Unsupported, &code, "Structure has no result yet");
            }
        };
        match analysis.inspect_placement(&request.key) {
            Some(data) => Answer::ready(data),
            None => Answer::unsupported("not_placed", "Structure placed no cell on this entity"),
        }
    }

    pub(crate) async fn matrix(&self, model: &ModelService) -> StructureMatrixResponse {
        match self.ready(model).await {
            Ok(ready) => ready.analysis.matrix_response(),
            Err(header) => StructureMatrixResponse {
                header: *header,
                matrix: None,
            },
        }
    }

    pub(crate) async fn graph(&self, model: &ModelService) -> StructureGraphResponse {
        match self.ready(model).await {
            Ok(ready) => ready.analysis.graph_response(),
            Err(header) => StructureGraphResponse {
                header: *header,
                graph: None,
            },
        }
    }

    /// Impact of the working tree of the analysed root against `base` (`HEAD` when `None`).
    pub(crate) async fn impact(
        &self,
        model: &ModelService,
        base: Option<String>,
    ) -> StructureImpactResponse {
        let ready = match self.ready(model).await {
            Ok(ready) => ready,
            Err(header) => {
                return StructureImpactResponse {
                    header: *header,
                    impact: None,
                };
            }
        };
        let key = base.clone().unwrap_or_else(|| "HEAD".into());
        if let Some(cached) = self.cache.lock().await.impacts.get(&key) {
            return cached.as_ref().clone();
        }
        let Ready {
            generation,
            index,
            analysis,
        } = ready;
        let computing = analysis.clone();
        let answer = tokio::task::spawn_blocking(move || {
            let index = index.lock().ok()?;
            Some(computing.impact_response(&index, base.as_deref()))
        })
        .await;
        let Ok(Some(answer)) = answer else {
            return StructureImpactResponse {
                header: poisoned(&generation),
                impact: None,
            };
        };
        let mut cache = self.cache.lock().await;
        if cache.generation == generation {
            cache.impacts.insert(key, Arc::new(answer.clone()));
        }
        answer
    }
}

/// The base the change set is measured against: the reviewed branch's base, else `HEAD`.
pub(crate) async fn review_base(state: &AppState) -> Option<String> {
    state
        .inner
        .review
        .read()
        .await
        .as_ref()
        .map(|target| target.base.clone())
}

impl StructureService {
    /// The cached analysis of the current Model generation with its Model, without computing anything.
    /// The graph mode is not checked: the placement it serves is the same in either mode.
    async fn cached(&self, model: &ModelService) -> Option<(Shared, Arc<StructureAnalysis>)> {
        let Snapshot::Ready { generation, index } = model.snapshot().await else {
            return None;
        };
        let cache = self.cache.lock().await;
        let analysis = cache.analysis.clone()?;
        (cache.generation == generation).then_some((index, analysis))
    }

    /// The changed entities of the review (`base`) with the layer and cell Structure placed them in and
    /// the file they live in (relative to the Model root), for the review roll-ups (ADR-0065). `None`
    /// unless the analysis is already cached: a request never waits for Structure.
    pub(crate) async fn changed_entities(
        &self,
        model: &ModelService,
        base: Option<String>,
    ) -> Option<Vec<fluid_core::ReviewedEntity>> {
        let (index, analysis) = self.cached(model).await?;
        let impact = self.impact(model, base).await.impact?;
        place(index, analysis, impact, false)
            .await
            .map(|set| set.entities)
    }
}

/// Puts each changed key in its cell and file. Blocking Model reads run off the async threads.
async fn place(
    index: Shared,
    analysis: Arc<StructureAnalysis>,
    impact: fluid_core::StructureImpact,
    with_unplaced: bool,
) -> Option<ChangeSet> {
    tokio::task::spawn_blocking(move || {
        let index = index.lock().ok()?;
        Some(analysis.change_set(&index, impact, with_unplaced))
    })
    .await
    .ok()?
}
