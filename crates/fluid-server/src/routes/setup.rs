//! HTTP surface for first-run setup: `GET /setup/status`, `POST /setup/propose`,
//! `POST /setup/apply`. Mounted under `/api` by `routes::api`.

use axum::{Json, Router, extract::State, routing::get, routing::post};
use fluid_core::{
    DetectedWorkspace, SetupApplyRequest, SetupApplyResult, SetupFacts, SetupPort,
    SetupProjectSummary, SetupProposal, SetupRequest, SetupStatus, parse_chat,
};

use crate::{
    AppState,
    error::ApiError,
    setup::{self, EnrichmentInput, FilesystemSetup, strip_chat_paths},
    workspace,
};

pub(crate) fn api() -> Router<AppState> {
    Router::new()
        .route("/status", get(status))
        .route("/propose", post(propose))
        .route("/apply", post(apply))
}

pub(crate) async fn status(State(state): State<AppState>) -> Result<Json<SetupStatus>, ApiError> {
    let registry = state.inner.projects.read().await;
    let active_id = registry
        .active()
        .map(|project| project.id)
        .unwrap_or_default();
    let plugins = state.plugins().await;
    let mut status = state
        .setup()
        .status(
            &active_id,
            setup::llm_available(),
            plugins.registry.all_manifests(),
        )
        .map_err(ApiError::from)?;
    status.projects = registry
        .list()
        .into_iter()
        .filter(|project| project.id != "default" || registry.is_configured())
        .map(|project| SetupProjectSummary {
            active: project.id == active_id,
            id: project.id,
            name: project.name,
            root: project.workspace_root,
        })
        .collect();
    Ok(Json(status))
}

pub(crate) async fn propose(
    State(state): State<AppState>,
    Json(request): Json<SetupRequest>,
) -> Result<Json<SetupProposal>, ApiError> {
    let detected = state.setup().detected_workspace();
    let pinned = detected
        .as_ref()
        .is_some_and(|found| request.guided().root.trim() == found.root);
    let mut request = request;
    if let Some(found) = &detected {
        request = pin_detected_root(request, found);
    }
    let manifests = state.plugins().await.registry.all_manifests();
    let enrichment = if setup::llm_available() {
        let guided = request.guided();
        let hints = request.chat_text().map(parse_chat).unwrap_or_default();
        let name = first_nonblank(&[guided.name.trim(), hints.name.as_str()])
            .unwrap_or("project")
            .to_string();
        let plugin_ids = if guided.plugins.is_empty() {
            manifests
                .iter()
                .map(|manifest| manifest.id.clone())
                .collect()
        } else {
            guided.plugins.clone()
        };
        let input = EnrichmentInput {
            text: request.chat_text().unwrap_or_default().to_string(),
            name,
            plugin_ids,
        };
        tokio::task::spawn_blocking(move || input.enrich())
            .await
            .ok()
            .flatten()
    } else {
        None
    };
    let facts = SetupFacts {
        known_plugins: manifests,
        enrichment,
        ..SetupFacts::default()
    };
    let mut proposal = FilesystemSetup
        .propose(&request, &facts)
        .map_err(ApiError::from)?;
    if pinned {
        if let Some(found) = &detected {
            proposal.warnings.push(format!(
                "Path and repositories come from the detected local project `{}`; chat text cannot change them.",
                found.root
            ));
        }
    }
    Ok(Json(proposal))
}

/// Once the guided root matches detection, chat may refine wording but never replace the path.
fn pin_detected_root(mut request: SetupRequest, detected: &DetectedWorkspace) -> SetupRequest {
    if let SetupRequest::Chat { text, guided } = &mut request {
        if guided
            .as_ref()
            .is_some_and(|value| value.root.trim() == detected.root)
        {
            *text = strip_chat_paths(text);
        }
    }
    request
}

pub(crate) async fn apply(
    State(state): State<AppState>,
    Json(request): Json<SetupApplyRequest>,
) -> Result<Json<SetupApplyResult>, ApiError> {
    let manifests = state.plugins().await.registry.all_manifests();
    let (result, project) = {
        let mut registry = state.inner.projects.write().await;
        let result = setup::apply_setup(&mut registry, state.setup(), request, &manifests)?;
        let project = registry
            .get(&result.project_id)
            .ok_or_else(|| ApiError::internal("applied project is missing from the registry"))?;
        (result, project)
    };
    workspace::replace(&state, &project, false).await?;
    state.setup().mark_project_selected();
    Ok(Json(result))
}

fn first_nonblank<'a>(values: &[&'a str]) -> Option<&'a str> {
    values
        .iter()
        .copied()
        .find(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use fluid_core::{SetupGuidedInput, WorkspaceSource};

    use super::*;

    fn detected() -> DetectedWorkspace {
        DetectedWorkspace {
            root: "/dev/project".to_string(),
            name: "project".to_string(),
            git_root: true,
            configured: false,
            source: WorkspaceSource::GitRoot,
            repo_paths: vec![".".to_string()],
        }
    }

    #[test]
    fn first_nonblank_ignores_whitespace() {
        assert_eq!(first_nonblank(&[" ", "Atlas"]), Some("Atlas"));
        assert_eq!(first_nonblank(&["", " "]), None);
    }

    #[test]
    fn detected_root_pins_chat_paths_without_touching_manual_entry() {
        let found = detected();
        let guided = SetupGuidedInput {
            root: found.root.clone(),
            ..SetupGuidedInput::default()
        };
        let request = SetupRequest::Chat {
            text: "Refine project Atlas at ~/other.".to_string(),
            guided: Some(guided),
        };
        let pinned = pin_detected_root(request, &found);
        assert_eq!(pinned.chat_text(), Some("Refine project Atlas at"));

        let manual = SetupRequest::Chat {
            text: "Use /tmp/manual".to_string(),
            guided: None,
        };
        let manual = pin_detected_root(manual, &found);
        assert_eq!(manual.chat_text(), Some("Use /tmp/manual"));
    }
}
