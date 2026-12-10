//! `GET /api/inspect` (ADR-0067): resolve an entity key against the Model, build the header, then ask
//! every Analysis plugin that declares `inspect` sections for them. The kernel never names a plugin; a
//! failing section is that section's `failed` state, never a failed endpoint. Answers are cached by
//! `(generation, key)`.

use std::{collections::HashMap, sync::Arc};

use fluid_core::{
    InspectProblem, InspectResponse, InspectSection, InspectSectionAnswer, InspectSectionRequest,
    InspectSectionState, PluginKind, PluginManifest,
};
use serde_json::Value;
use tokio::sync::Mutex;
use tracing::Instrument;

use crate::{
    AppState,
    error::ApiError,
    model_service::{ModelService, Shared, Snapshot},
};

/// Entries kept for one generation; the cache is dropped when the generation changes.
const MAX_CACHED: usize = 256;

#[derive(Default)]
pub(crate) struct InspectCache {
    slot: Mutex<(String, HashMap<String, Arc<InspectResponse>>)>,
}

impl InspectCache {
    async fn get(&self, generation: &str, key: &str) -> Option<Arc<InspectResponse>> {
        let slot = self.slot.lock().await;
        (slot.0 == generation).then(|| slot.1.get(key).cloned())?
    }

    async fn put(&self, response: Arc<InspectResponse>) {
        let mut slot = self.slot.lock().await;
        if slot.0 != response.generation {
            *slot = (response.generation.clone(), HashMap::new());
        }
        if slot.1.len() >= MAX_CACHED {
            slot.1.clear();
        }
        slot.1.insert(response.header.key.clone(), response);
    }
}

/// Runs `read` over the ready Model of `request.generation` off the async threads. A Model that moved on
/// or a stopped task is a typed `failed` answer.
pub(crate) async fn with_model<T: Send + 'static>(
    model: &ModelService,
    request: &InspectSectionRequest,
    read: impl FnOnce(&fluid_index::ModelIndex, &str) -> Option<T> + Send + 'static,
) -> Result<Option<T>, Box<InspectSectionAnswer>> {
    let failed = |code: &str, message: &str| {
        Box::new(InspectSectionAnswer::refused(
            InspectSectionState::Failed,
            code,
            message,
        ))
    };
    let index = match model.snapshot().await {
        Snapshot::Ready { generation, index } if generation == request.generation => index,
        Snapshot::Ready { .. } => return Err(failed("model_changed", "the Model was rebuilt")),
        _ => return Err(failed("model_not_ready", "the Model is not ready")),
    };
    let key = request.key.clone();
    tokio::task::spawn_blocking(move || {
        let index = index.lock().ok()?;
        Some(read(&index, &key))
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| failed("inspect_stopped", "the Model read stopped"))
}

/// The `model` plugin's sections.
pub(crate) async fn model_section(
    model: &ModelService,
    request: InspectSectionRequest,
) -> InspectSectionAnswer {
    match request.section.as_str() {
        "edges" => match with_model(model, &request, |index, key| index.inspect_edges(key)).await {
            Ok(Some(data)) => InspectSectionAnswer::ready(data),
            Ok(_) => gone(),
            Err(answer) => *answer,
        },
        other => InspectSectionAnswer::unsupported(
            "inspect_unsupported",
            format!("no section `{other}`"),
        ),
    }
}

pub(crate) fn gone() -> InspectSectionAnswer {
    InspectSectionAnswer::refused(
        InspectSectionState::Failed,
        "entity_not_found",
        "the entity is no longer in the Model",
    )
}

fn problem(code: &str, message: &str) -> InspectProblem {
    InspectProblem {
        code: code.into(),
        message: message.into(),
    }
}

/// Builds (or serves from the cache) the answer for `key` against the Model of the active project.
pub(crate) async fn inspect(state: &AppState, key: &str) -> Result<Arc<InspectResponse>, ApiError> {
    let (generation, index): (String, Shared) = match state.inner.model.snapshot().await {
        Snapshot::Ready { generation, index } => (generation, index),
        Snapshot::Indexing { .. } => {
            return Err(
                ApiError::conflict("the Model is still indexing").with_code("model_indexing")
            );
        }
        Snapshot::Failed(status) => {
            return Err(
                ApiError::unavailable(status.error.unwrap_or_default()).with_code("model_failed")
            );
        }
    };
    if let Some(hit) = state.inner.inspect.get(&generation, key).await {
        return Ok(hit);
    }
    let wanted = key.to_string();
    let header = tokio::task::spawn_blocking(move || index.lock().ok()?.inspect_header(&wanted))
        .await
        .map_err(|error| {
            tracing::error!(%error, "inspect header task stopped");
            ApiError::internal("the Model read stopped")
        })?
        .ok_or_else(|| {
            ApiError::not_found(format!("no entity `{key}`")).with_code("entity_not_found")
        })?;
    let plugins = state.plugins().await;
    let mut sections = Vec::new();
    for manifest in plugins.registry.manifests(PluginKind::Analysis) {
        let Some(port) = plugins.registry.analysis(&manifest.id) else {
            continue;
        };
        for decl in declared(manifest).filter(|decl| decl.applies_to(&header.kind)) {
            let request = InspectSectionRequest {
                section: decl.id.clone(),
                key: header.key.clone(),
                kind: header.kind.clone(),
                generation: generation.clone(),
            };
            let span =
                tracing::info_span!("inspect_section", plugin = %manifest.id, section = %decl.id);
            let answer = port.inspect_section(request).instrument(span).await;
            if answer.state != InspectSectionState::Ready {
                tracing::warn!(plugin = %manifest.id, section = %decl.id, "inspect section not ready");
            }
            sections.push(InspectSection {
                id: decl.id.clone(),
                title: decl.title.clone(),
                source: manifest.id.clone(),
                state: answer.state,
                problem: answer.problem.or_else(|| {
                    (answer.state != InspectSectionState::Ready)
                        .then(|| problem("inspect_failed", "the section has no answer"))
                }),
                data: if answer.state == InspectSectionState::Ready {
                    answer.data
                } else {
                    Value::Null
                },
            });
        }
    }
    let response = Arc::new(InspectResponse {
        header,
        sections,
        generation,
    });
    state.inner.inspect.put(response.clone()).await;
    Ok(response)
}

fn declared(manifest: &PluginManifest) -> impl Iterator<Item = &fluid_core::InspectSectionDecl> {
    manifest
        .inspect
        .iter()
        .flat_map(|inspect| inspect.sections.iter())
}
