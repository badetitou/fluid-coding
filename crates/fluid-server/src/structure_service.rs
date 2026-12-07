//! The Structure analysis plugin over the served Model (ADR-0063 R3).
//!
//! One cache slot, keyed by the Model generation: the matrix and graph are computed once per
//! generation from the same `Model` `ModelService` holds, and the impact once per generation and base.
//! A Model that is still indexing or failed answers a typed state instead of an error.

use std::{collections::HashMap, sync::Arc};

use fluid_core::{
    StructureGraphResponse, StructureHeader, StructureImpactResponse, StructureMatrixResponse,
    StructureProblem, StructureState,
};
use fluid_index::{StructureAnalysis, structure_header};
use tokio::sync::Mutex;

use crate::{
    AppState,
    model_service::{ModelService, Shared, Snapshot},
};

#[derive(Default)]
pub(crate) struct StructureService {
    cache: Mutex<Cache>,
}

#[derive(Default)]
struct Cache {
    generation: String,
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
        {
            let cache = self.cache.lock().await;
            if cache.generation == generation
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
            Some(StructureAnalysis::compute(&index, &wanted))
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
            analysis: Some(analysis.clone()),
            impacts: HashMap::new(),
        };
        Ok(Ready {
            generation,
            index,
            analysis,
        })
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

    /// The change set Change Shape groups: placed entities (plus the unplaced ones, in the `unplaced`
    /// cell), the delete-only files and Structure's layers. Computes Structure when it is not cached
    /// yet; a Model that is indexing or failed is the header that says so.
    pub(crate) async fn change_set(
        &self,
        model: &ModelService,
        base: Option<String>,
    ) -> Result<ChangeSet, Box<StructureHeader>> {
        let Ready {
            index, analysis, ..
        } = self.ready(model).await?;
        let response = self.impact(model, base).await;
        let Some(impact) = response.impact else {
            return Err(Box::new(response.header));
        };
        let generation = response.header.generation.clone();
        place(index, analysis, impact, true)
            .await
            .ok_or_else(|| Box::new(poisoned(&generation)))
    }
}

/// What Change Shape groups.
pub(crate) struct ChangeSet {
    pub(crate) entities: Vec<fluid_core::ReviewedEntity>,
    pub(crate) deleted_files: Vec<String>,
    pub(crate) layers: Vec<fluid_core::StructureLayer>,
}

/// Puts each changed key in its cell and file. Blocking Model reads run off the async threads.
async fn place(
    index: Shared,
    analysis: Arc<StructureAnalysis>,
    impact: fluid_core::StructureImpact,
    with_unplaced: bool,
) -> Option<ChangeSet> {
    tokio::task::spawn_blocking(move || {
        let mut owner = HashMap::new();
        for cell in analysis.cells() {
            for member in &cell.members {
                owner.insert(member.as_str(), (cell.layer.as_str(), cell.domain.as_str()));
            }
        }
        let index = index.lock().ok()?;
        let path_of = |key: &str| Some(index.model().by_key(key)?.file()?.to_string());
        let mut entities: Vec<_> = impact
            .changed_entities
            .iter()
            .filter_map(|key| {
                let (layer, cell) = owner.get(key.as_str())?;
                Some(fluid_core::ReviewedEntity {
                    layer: layer.to_string(),
                    cell: cell.to_string(),
                    path: path_of(key)?,
                })
            })
            .collect();
        if with_unplaced {
            let unplaced = impact.unplaced_keys.iter().filter_map(|key| {
                Some(fluid_core::ReviewedEntity {
                    layer: fluid_core::UNPLACED.into(),
                    cell: fluid_core::UNPLACED.into(),
                    path: path_of(key)?,
                })
            });
            entities.extend(unplaced);
        }
        Some(ChangeSet {
            entities,
            deleted_files: impact.deleted_files,
            layers: analysis.layers().to_vec(),
        })
    })
    .await
    .ok()?
}
