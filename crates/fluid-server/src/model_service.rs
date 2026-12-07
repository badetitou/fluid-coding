//! The Model of the checkout the views read, built in the background (ADR-0063 R2).
//!
//! One slot holds the current root's `ModelIndex`, its status and its analysis. Activating a root
//! starts a build on the blocking pool and answers immediately, so `/api/health` never waits. Each
//! build or rebuilding update bumps the generation; the analysis is computed once per generation.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex as StdMutex},
};

use fluid_core::{AnalysisError, ModelAnalysis, ModelState, ModelStatus, Project, WorkspacePort};
use fluid_index::{ModelError, ModelIndex, ModelOptions};
use tokio::sync::Mutex;

use crate::AppState;

fn not_ready(message: &str) -> AnalysisError {
    AnalysisError::NotReady {
        message: message.into(),
    }
}

fn stopped(message: impl Into<String>) -> AnalysisError {
    AnalysisError::Internal {
        code: None,
        message: message.into(),
    }
}

pub(crate) type Shared = Arc<StdMutex<ModelIndex>>;

/// What an analysis plugin finds when it asks for the Model.
pub(crate) enum Snapshot {
    Indexing { generation: String },
    Failed(ModelStatus),
    Ready { generation: String, index: Shared },
}

#[derive(Default)]
pub(crate) struct ModelService {
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    /// Bumped on every activation so a build that finishes late cannot overwrite a newer root.
    epoch: u64,
    /// Bumped on every build or rebuilding update: the model generation.
    generation: u64,
    root: Option<PathBuf>,
    index: Option<Shared>,
    status: Option<ModelStatus>,
    analysis: Option<Arc<ModelAnalysis>>,
}

/// The checkout the Model describes: the active repo of the project.
pub(crate) fn project_root(project: &Project) -> PathBuf {
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo);
    let local = repo.and_then(|repo| repo.local_path()).unwrap_or(".");
    Path::new(&project.workspace_root).join(local)
}

fn options() -> ModelOptions {
    ModelOptions {
        languages: None,
        scip: std::env::var_os("FLUID_MODEL_SCIP").is_some(),
    }
}

fn status_of(state: ModelState, generation: u64) -> ModelStatus {
    ModelStatus {
        state,
        generation: format!("model:{generation}"),
        error_code: None,
        error: None,
        languages: Vec::new(),
        entities: 0,
        relations: 0,
        build_ms: 0,
        update_ms: None,
    }
}

fn failed(code: &str, message: String, generation: u64) -> ModelStatus {
    ModelStatus {
        error_code: Some(code.to_string()),
        error: Some(message),
        ..status_of(ModelState::Failed, generation)
    }
}

impl ModelService {
    /// Starts building the Model of `root`, replacing whatever was current. Returns at once.
    pub(crate) async fn activate(
        self: &Arc<Self>,
        root: PathBuf,
        workspace: Arc<dyn WorkspacePort>,
    ) {
        let epoch = {
            let mut slot = self.slot.lock().await;
            slot.epoch += 1;
            slot.root = Some(root.clone());
            slot.index = None;
            slot.analysis = None;
            slot.generation += 1;
            slot.status = Some(status_of(ModelState::Indexing, slot.generation));
            slot.epoch
        };
        let service = self.clone();
        tokio::spawn(async move {
            let path = root.clone();
            let built = tokio::task::spawn_blocking(move || {
                ModelIndex::build_with(&path, options(), workspace)
            })
            .await;
            let mut slot = service.slot.lock().await;
            if slot.epoch != epoch {
                return;
            }
            slot.generation += 1;
            let generation = slot.generation;
            match built {
                Ok(Ok(index)) => {
                    slot.status = Some(index.status(&format!("model:{generation}"), None));
                    slot.index = Some(Arc::new(StdMutex::new(index)));
                }
                Ok(Err(error)) => {
                    slot.status = Some(failed(error.code(), error.to_string(), generation));
                }
                Err(error) => {
                    tracing::error!(%error, "model build task stopped");
                    slot.status =
                        Some(failed("model_build_stopped", error.to_string(), generation));
                }
            }
        });
    }

    /// No project to describe (demo mode): the status says so instead of staying empty.
    pub(crate) async fn deactivate(&self) {
        let mut slot = self.slot.lock().await;
        slot.epoch += 1;
        slot.root = None;
        slot.index = None;
        slot.analysis = None;
        slot.generation += 1;
        slot.status = Some(failed(
            "no_project",
            "no project is configured".into(),
            slot.generation,
        ));
    }

    /// The ready Model with its generation, or why there is none yet.
    pub(crate) async fn snapshot(&self) -> Snapshot {
        let slot = self.slot.lock().await;
        let status = slot
            .status
            .clone()
            .unwrap_or_else(|| failed("no_project", "no project is configured".into(), 0));
        match (status.state, &slot.index) {
            (ModelState::Ready, Some(index)) => Snapshot::Ready {
                generation: status.generation,
                index: index.clone(),
            },
            (ModelState::Failed, _) => Snapshot::Failed(status),
            _ => Snapshot::Indexing {
                generation: status.generation,
            },
        }
    }

    pub(crate) async fn status(&self) -> ModelStatus {
        let slot = self.slot.lock().await;
        slot.status
            .clone()
            .unwrap_or_else(|| failed("no_project", "no project is configured".into(), 0))
    }

    /// Updates the Model incrementally from the checkout; a new generation only when it changed.
    pub(crate) async fn refresh(&self) -> Result<ModelStatus, AnalysisError> {
        let (index, epoch) = {
            let slot = self.slot.lock().await;
            let index = slot
                .index
                .clone()
                .ok_or_else(|| not_ready("the model is not ready"))?;
            (index, slot.epoch)
        };
        let update = tokio::task::spawn_blocking(move || {
            let mut index = index.lock().map_err(|_| ModelError::AnalysisFailed {
                message: "model lock poisoned".into(),
            })?;
            index.refresh()
        })
        .await
        .map_err(|error| stopped(format!("model update stopped: {error}")))?
        .map_err(model_error)?;
        let mut slot = self.slot.lock().await;
        if slot.epoch != epoch || !update.rebuilt {
            return slot
                .status
                .clone()
                .ok_or_else(|| not_ready("the model is not ready"));
        }
        slot.generation += 1;
        let name = format!("model:{}", slot.generation);
        let update_ms = u32::try_from(update.elapsed.as_millis()).unwrap_or(u32::MAX);
        let status = match slot.index.as_ref().map(|index| index.lock()) {
            Some(Ok(index)) => index.status(&name, Some(update_ms)),
            _ => return Err(stopped("model lock poisoned")),
        };
        slot.status = Some(status.clone());
        slot.analysis = None;
        Ok(status)
    }

    /// The analysis of the current generation, computed on first use.
    pub(crate) async fn analysis(&self) -> Result<Arc<ModelAnalysis>, AnalysisError> {
        let (index, generation) = {
            let slot = self.slot.lock().await;
            let status = slot.status.as_ref();
            match (status.map(|s| s.state), &slot.analysis, &slot.index) {
                (Some(ModelState::Ready), Some(cached), _) => return Ok(cached.clone()),
                (Some(ModelState::Ready), None, Some(index)) => (
                    index.clone(),
                    status.map(|s| s.generation.clone()).unwrap_or_default(),
                ),
                (Some(ModelState::Failed), ..) => {
                    let message = status.and_then(|s| s.error.clone()).unwrap_or_default();
                    return Err(AnalysisError::Unavailable {
                        code: "model_failed",
                        message,
                    });
                }
                _ => return Err(not_ready("the model is still indexing")),
            }
        };
        let wanted = generation.clone();
        let computed = tokio::task::spawn_blocking(move || {
            let index = index.lock().map_err(|_| ModelError::AnalysisFailed {
                message: "model lock poisoned".into(),
            })?;
            index.analyze(&wanted)
        })
        .await
        .map_err(|error| stopped(format!("model analysis stopped: {error}")))?
        .map_err(model_error)?;
        let computed = Arc::new(computed);
        let mut slot = self.slot.lock().await;
        if slot.status.as_ref().map(|s| s.generation.as_str()) == Some(generation.as_str()) {
            slot.analysis = Some(computed.clone());
        }
        Ok(computed)
    }
}

fn model_error(error: ModelError) -> AnalysisError {
    AnalysisError::Internal {
        code: Some(error.code()),
        message: error.to_string(),
    }
}

/// Points the Model at the active project's checkout, or clears it in demo mode.
pub(crate) async fn follow_project(state: &AppState, project: &Project, demo_mode: bool) {
    let settings_root = (!demo_mode).then(|| crate::plugin_registry::plugin_root(project));
    state.inner.structure.follow(settings_root).await;
    let workspace = if demo_mode {
        None
    } else {
        state.repository().await.ok()
    };
    match workspace {
        Some(workspace) => {
            let root = project_root(project);
            state.inner.model.activate(root, workspace).await
        }
        None => state.inner.model.deactivate().await,
    }
}

/// Server start: build the Model of the active project, if one is configured.
pub(crate) async fn start(state: &AppState) {
    let project = {
        let projects = state.inner.projects.read().await;
        projects
            .is_configured()
            .then(|| projects.active())
            .flatten()
    };
    match project {
        Some(project) => follow_project(state, &project, false).await,
        None => state.inner.model.deactivate().await,
    }
}
