//! `GET` and `PUT /api/review/state`: the reviewer's marks on the files of the active review target
//! (ADR-0065). The key comes from the server's target, never from the client; hashes and times are
//! stamped here, never accepted. The rules are in `fluid_core::review_state`, the file in
//! `fluid_index::review_state`.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::{
    CurrentHashes, FileMove, ReviewKey, ReviewStateRequest, ReviewStateResponse, apply_review_ops,
    build_review_response, build_review_response_following,
};
use fluid_index::{LoadedReviewState, ReviewStateError};
use serde_json::json;

use crate::{AppState, error::ApiError, projects::configured_project, time};

/// The active review target as the state sees it.
struct Target {
    key: ReviewKey,
    /// The project's main checkout, where `.fluid-coding/reviews/` lives.
    project_root: PathBuf,
    /// The reviewed worktree, where files are hashed.
    review_root: PathBuf,
}

async fn target(state: &AppState) -> Result<Target, ApiError> {
    let review = state.inner.review.read().await.clone();
    let Some(review) = review else {
        return Err(ApiError::conflict("no branch is under review").with_code("no_review_target"));
    };
    let project = configured_project(state).await?;
    let repo = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .and_then(|repo| repo.local_path())
        .unwrap_or(".")
        .to_string();
    Ok(Target {
        key: ReviewKey {
            project: project.id.clone(),
            repo,
            base: review.base,
            branch: review.branch,
        },
        project_root: PathBuf::from(&project.workspace_root),
        review_root: review.path,
    })
}

/// One lock per state file, so two `PUT`s on the same review serialize.
fn lock_for(key: &ReviewKey) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    locks.entry(key.joined()).or_default().clone()
}

impl From<ReviewStateError> for ApiError {
    fn from(error: ReviewStateError) -> Self {
        let unsupported = matches!(error, ReviewStateError::Unsupported { .. });
        tracing::warn!(%error, "review state failed");
        let api = Self::internal(error.to_string());
        if unsupported {
            api.with_code("review_state_unsupported")
        } else {
            api
        }
    }
}

/// What a request works on: the stored state, the changed files now, and the head commit.
struct Snapshot {
    loaded: LoadedReviewState,
    current: CurrentHashes,
    head: Option<String>,
}

async fn snapshot(target: &Target) -> Result<Snapshot, ApiError> {
    let (project_root, review_root) = (target.project_root.clone(), target.review_root.clone());
    let (key, base) = (target.key.clone(), target.key.base.clone());
    tokio::task::spawn_blocking(move || {
        let loaded = fluid_index::load_review_state(&project_root, &key, time::now_unix())?;
        let current = fluid_index::review_change_set(&review_root, &base)?;
        let head = fluid_index::review_head_commit(&review_root);
        Ok::<_, ReviewStateError>(Snapshot {
            loaded,
            current,
            head,
        })
    })
    .await
    .map_err(|error| ApiError::internal(format!("review state task stopped: {error}")))?
    .map_err(ApiError::from)
}

async fn respond(
    state: &AppState,
    target: &Target,
    loaded: &LoadedReviewState,
    current: &CurrentHashes,
) -> ReviewStateResponse {
    let entities = state
        .inner
        .structure
        .changed_entities(&state.inner.model, Some(target.key.base.clone()))
        .await;
    let moves = file_moves(state, target, loaded, current).await;
    build_review_response_following(
        &loaded.state,
        loaded.recovered,
        current,
        entities.as_deref(),
        &moves,
    )
}

/// The `exact` file moves of the change, asked only when a mark's file is gone (ADR-0065 amendment):
/// no mark, no detection. Any failure is logged and means "no move": the mark stays an orphan.
async fn file_moves(
    state: &AppState,
    target: &Target,
    loaded: &LoadedReviewState,
    current: &CurrentHashes,
) -> Vec<FileMove> {
    let gone = |path: &String| current.get(path).is_none_or(Option::is_none);
    if !loaded.state.marks.keys().any(gone) {
        return Vec::new();
    }
    let crate::model_service::Snapshot::Ready { index, .. } = state.inner.model.snapshot().await
    else {
        return Vec::new();
    };
    let base = target.key.base.clone();
    let moves = tokio::task::spawn_blocking(move || {
        let index = index.lock().ok()?;
        fluid_index::exact_file_moves(&index, &base)
            .inspect_err(
                |error| tracing::warn!(code = error.code(), %error, "review marks: no file moves"),
            )
            .ok()
    })
    .await;
    moves.ok().flatten().unwrap_or_default()
}

pub(crate) async fn get(
    State(state): State<AppState>,
) -> Result<Json<ReviewStateResponse>, ApiError> {
    let target = target(&state).await?;
    let Snapshot {
        loaded, current, ..
    } = {
        let lock = lock_for(&target.key);
        let _guard = lock.lock().await;
        snapshot(&target).await?
    };
    Ok(Json(respond(&state, &target, &loaded, &current).await))
}

/// The read-only review state analysis plugins receive (ADR-0066), for the active review target.
/// `None` without a review target, and when the state cannot be read (logged): a plugin must still
/// answer without it.
pub(crate) async fn for_analysis(state: &AppState) -> Option<fluid_core::ReviewState> {
    let target = target(state).await.ok()?;
    let loaded = {
        let lock = lock_for(&target.key);
        let _guard = lock.lock().await;
        snapshot(&target).await
    };
    match loaded {
        Ok(Snapshot {
            loaded, current, ..
        }) => Some(fluid_core::ReviewState::from(&build_review_response(
            &loaded.state,
            loaded.recovered,
            &current,
            None,
        ))),
        Err(error) => {
            tracing::warn!(?error, "analysis runs without review state");
            None
        }
    }
}

/// Load, check, apply and save under the key's lock; the response (which may ask Structure) is built
/// after the lock is released. The flag says the `ifRevision` did not match.
async fn write(
    target: &Target,
    request: &ReviewStateRequest,
) -> Result<(Snapshot, bool), ApiError> {
    let lock = lock_for(&target.key);
    let _guard = lock.lock().await;
    let mut snapshot = snapshot(target).await?;
    if request
        .if_revision
        .is_some_and(|wanted| wanted != snapshot.loaded.state.revision)
    {
        return Ok((snapshot, true));
    }
    apply_review_ops(
        &mut snapshot.loaded.state,
        &request.ops,
        &snapshot.current,
        &time::now_iso(),
        snapshot.head.as_deref(),
    )
    .map_err(|missing| {
        ApiError::unprocessable(format!("`{}` is not in the change set", missing.0))
            .with_code("path_not_in_change")
    })?;
    if !request.ops.is_empty() {
        let (root, saved) = (target.project_root.clone(), snapshot.loaded.state.clone());
        tokio::task::spawn_blocking(move || fluid_index::save_review_state(&root, &saved))
            .await
            .map_err(|error| ApiError::internal(format!("review state task stopped: {error}")))??;
    }
    Ok((snapshot, false))
}

pub(crate) async fn put(
    State(state): State<AppState>,
    Json(request): Json<ReviewStateRequest>,
) -> Result<Response, ApiError> {
    let target = target(&state).await?;
    let (snapshot, conflict) = write(&target, &request).await?;
    let body = respond(&state, &target, &snapshot.loaded, &snapshot.current).await;
    if conflict {
        let payload = json!({
            "error": "the review state changed since it was read",
            "code": "revision_conflict",
            "files": [],
            "state": body,
        });
        return Ok((StatusCode::CONFLICT, Json(payload)).into_response());
    }
    Ok(Json(body).into_response())
}

#[cfg(test)]
#[path = "review_state_tests.rs"]
pub(super) mod tests;
