use axum::{
    Extension, Json,
    extract::{Path, State},
};
use fluid_core::{Project, ProjectSettings, Repo};
use std::path::Path as FsPath;

use crate::{AppState, CreateProjectRequest, ProjectPatch, Surface, error::ApiError, workspace};

/// `settings.verification.testCommand` is a command the server runs as the user, and `settings.aiReview`
/// sets how much of the change leaves for an agent: only a loopback caller may set either (ADR-0066).
/// Checked on the typed request, so no parser difference can slip past it.
fn loopback_only(surface: Surface, settings: Option<&ProjectSettings>) -> Result<(), ApiError> {
    let Some(settings) = settings.filter(|_| surface == Surface::Lan) else {
        return Ok(());
    };
    let (what, set) = if settings.verification.is_some() {
        ("settings.verification (the test command)", true)
    } else {
        (
            "settings.aiReview (the AI review budget)",
            settings.ai_review.is_some(),
        )
    };
    if !set {
        return Ok(());
    }
    tracing::warn!("a paired device tried to set {what}");
    Err(
        ApiError::forbidden(format!("{what} can only be edited from this computer"))
            .with_code("loopback_only"),
    )
}

pub(crate) async fn list(State(state): State<AppState>) -> Json<Vec<Project>> {
    Json(state.inner.projects.read().await.list())
}

pub(crate) async fn get(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Project>, ApiError> {
    state
        .inner
        .projects
        .read()
        .await
        .get(&id)
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("project `{id}` not found")))
}

pub(crate) async fn create(
    State(state): State<AppState>,
    surface: Option<Extension<Surface>>,
    Json(request): Json<CreateProjectRequest>,
) -> Result<Json<Project>, ApiError> {
    // No surface marker (a router built without `build`) is treated as the network: fail closed.
    let surface = surface.map_or(Surface::Lan, |Extension(surface)| surface);
    loopback_only(surface, Some(&request.settings))?;
    let project = {
        let mut registry = state.inner.projects.write().await;
        registry.upsert(request)?
    };
    workspace::replace(&state, &project, false).await?;
    select_session_root(&state, &project).await;
    Ok(Json(project))
}

pub(crate) async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    surface: Option<Extension<Surface>>,
    Json(patch): Json<ProjectPatch>,
) -> Result<Json<Project>, ApiError> {
    let surface = surface.map_or(Surface::Lan, |Extension(surface)| surface);
    loopback_only(surface, patch.settings.as_ref())?;
    let project = state.inner.projects.write().await.patch(&id, patch)?;
    Ok(Json(project))
}

pub(crate) async fn activate(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Project>, ApiError> {
    let project = state
        .inner
        .projects
        .read()
        .await
        .get(&id)
        .ok_or_else(|| ApiError::not_found(format!("project `{id}` not found")))?;
    let demo_mode = workspace::is_demo(&state, &project).await;
    workspace::replace(&state, &project, demo_mode).await?;
    let project = state.inner.projects.write().await.activate(&id)?;
    select_session_root(&state, &project).await;
    state.setup().mark_project_selected();
    Ok(Json(project))
}

async fn select_session_root(state: &AppState, project: &Project) {
    let root = FsPath::new(&project.workspace_root);
    *state.inner.chat_sessions.lock().await = crate::chat_sessions::ChatSessionStore::new(root);
    *state.inner.traces.lock().await = crate::session_traces::SessionTraceStore::new(root);
}

pub(crate) async fn repos(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<Repo>>, ApiError> {
    state
        .inner
        .projects
        .read()
        .await
        .repos(&id)
        .map(Json)
        .ok_or_else(|| ApiError::not_found(format!("project `{id}` not found")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Router,
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode, header},
    };
    use serde_json::{Value, json};
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };
    use tower::ServiceExt;

    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new() -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "fluid-project-routes-{nanos}-{}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("sandbox");
            Self(path)
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    async fn call(router: &Router, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .expect("request"),
            )
            .await
            .expect("response");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn project_routes_create_activate_patch_and_list_repos() {
        let sandbox = Sandbox::new();
        let state = AppState::try_new_in(sandbox.0.clone()).expect("state");
        let router = Router::new().nest("/api", crate::routes::api(state));
        let root = sandbox.0.to_string_lossy().to_string();
        let create = json!({
            "id": "atlas",
            "name": "Atlas",
            "root": root,
            "repos": [
                { "key": "web", "path": "apps/web" },
                { "key": "core", "path": "crates/core" }
            ]
        });
        let (status, created) = call(&router, Method::POST, "/api/projects", create).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(created["id"], "atlas");
        assert_eq!(created["activeRepo"], "web");
        assert!(sandbox.0.join(".fluid-coding/project.json").exists());
        assert!(
            sandbox
                .0
                .join(".fluid-home/.fluid-coding/projects.json")
                .exists()
        );

        let (status, listed) = call(&router, Method::GET, "/api/projects", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        let projects = listed.as_array().expect("projects");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0]["id"], "atlas");

        let (status, repositories) = call(
            &router,
            Method::GET,
            "/api/projects/atlas/repos",
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(repositories.as_array().expect("repos").len(), 2);
        assert_eq!(repositories[1]["key"], "core");

        let (status, activated) = call(
            &router,
            Method::POST,
            "/api/projects/atlas/activate",
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(activated["activeRepo"], "web");

        let (status, patched) = call(
            &router,
            Method::PATCH,
            "/api/projects/atlas",
            json!({ "activeRepo": "core", "name": "Atlas workspace" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(patched["activeRepo"], "core");
        assert_eq!(patched["name"], "Atlas workspace");

        let (status, fetched) =
            call(&router, Method::GET, "/api/projects/atlas", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(fetched["activeRepo"], "core");

        let (status, _) = call(
            &router,
            Method::GET,
            "/api/projects/missing/repos",
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    fn issue(root: &Path, title: &str) {
        let issues = root.join(".claude/issues");
        fs::create_dir_all(&issues).expect("issues dir");
        fs::write(
            issues.join("1-task.md"),
            format!("---\nid: 1\ntitle: {title}\nstatus: todo\n---\nBody\n"),
        )
        .expect("issue");
    }

    async fn task_titles(router: &Router) -> Vec<String> {
        let (status, tasks) = call(router, Method::GET, "/api/tasks", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        tasks
            .as_array()
            .expect("tasks")
            .iter()
            .map(|task| task["title"].as_str().expect("title").to_string())
            .collect()
    }

    #[tokio::test]
    async fn activating_a_project_replaces_the_task_board() {
        let sandbox = Sandbox::new();
        let state = AppState::try_new_in(sandbox.0.clone()).expect("state");
        let router = Router::new().nest("/api", crate::routes::api(state));
        for (id, title) in [("atlas", "Atlas issue"), ("model", "Model issue")] {
            let root = sandbox.0.join(id);
            issue(&root, title);
            let (status, _) = call(
                &router,
                Method::POST,
                "/api/projects",
                json!({
                    "id": id,
                    "name": id,
                    "root": root.to_string_lossy(),
                    "repos": [{ "key": "main", "path": "." }],
                }),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
        }

        // Creating a project activates it; its own issues replace the startup board.
        assert_eq!(task_titles(&router).await, ["Model issue"]);

        let (status, _) = call(
            &router,
            Method::POST,
            "/api/projects/atlas/activate",
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(task_titles(&router).await, ["Atlas issue"]);

        let (status, _) = call(
            &router,
            Method::POST,
            "/api/projects/model/activate",
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(task_titles(&router).await, ["Model issue"]);
    }
}
