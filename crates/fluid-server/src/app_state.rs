use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use fluid_core::{
    CheckpointStore, CodeGraph, CodeMatrix, Impact, ImpactRequest, MatrixSpec, PatchProposal,
    TagIndex, TaskStore, analyze_impact, build_matrix,
};
use tokio::sync::RwLock;

use crate::demo;

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub(crate) graph: CodeGraph,
    pub(crate) spec: MatrixSpec,
    pub(crate) matrix: CodeMatrix,
    pub(crate) impact: Impact,
    pub(crate) tags: RwLock<TagIndex>,
    pub(crate) tasks: RwLock<TaskStore>,
    pub(crate) patches: RwLock<BTreeMap<String, PatchProposal>>,
    pub(crate) checkpoints: RwLock<CheckpointStore>,
    pub(crate) workspace: PathBuf,
    pub(crate) generation: String,
    pub(crate) changed_files: Vec<String>,
}

impl AppState {
    pub(crate) fn try_new() -> Result<Self, serde_json::Error> {
        let workspace = std::env::var_os("FLUID_WORKSPACE")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        Self::try_new_in(workspace)
    }

    pub(crate) fn try_new_in(workspace: PathBuf) -> Result<Self, serde_json::Error> {
        let demo = demo::load()?;
        let generation = "demo@2026-11-25".to_string();
        let matrix = build_matrix(&demo.graph, &demo.spec, &generation);
        let request = ImpactRequest {
            base: "main".into(),
            head: None,
            changed_files: demo.changed.files.clone(),
            changed_symbols: demo.changed.symbols.clone(),
            max_depth: 3,
        };
        let impact = analyze_impact(&demo.graph, &demo.spec, &request);
        let tags = TagIndex::from_tags(demo.tags);
        Ok(Self {
            inner: Arc::new(Inner {
                graph: demo.graph,
                spec: demo.spec,
                matrix,
                impact,
                tags: RwLock::new(tags),
                tasks: RwLock::new(TaskStore::from_tasks(demo.tasks)),
                patches: RwLock::new(BTreeMap::new()),
                checkpoints: RwLock::new(CheckpointStore::default()),
                workspace,
                generation,
                changed_files: demo.changed.files,
            }),
        })
    }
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
    use std::time::{SystemTime, UNIX_EPOCH};
    use tower::ServiceExt;

    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let directory = std::env::temp_dir()
                .join(format!("fluid-edit-{tag}-{nanos}-{}", std::process::id()));
            std::fs::create_dir_all(&directory).expect("temp workspace");
            Self(directory)
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn call(router: &Router, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let payload = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload))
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

    fn proposal(path: &str, old: &str, new: &str) -> Value {
        let mut old_lines = Vec::new();
        if !old.is_empty() {
            old_lines.push(old);
        }
        let old_start = if old.is_empty() { 1 } else { 2 };
        json!({
            "id": "",
            "taskKey": "local:12",
            "summary": "Rename a line",
            "files": [{
                "path": path,
                "hunks": [{ "oldStart": old_start, "oldLines": old_lines, "newLines": [new] }],
            }],
        })
    }

    #[tokio::test]
    async fn propose_apply_and_restore_a_patch() {
        let workspace = Sandbox::new("round-trip");
        let file = workspace.0.join("src/hello.txt");
        std::fs::create_dir_all(file.parent().expect("parent")).expect("directory");
        std::fs::write(&file, "one\ntwo\n").expect("seed file");
        let state = AppState::try_new_in(workspace.0.clone()).expect("state");
        let router = Router::new().nest("/api", crate::routes::api(state));

        let (status, proposed) = call(
            &router,
            Method::POST,
            "/api/edits/propose",
            proposal("src/hello.txt", "two", "TWO"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let id = proposed["id"].as_str().expect("id");
        assert_eq!(id, "edit-1");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "one\ntwo\n");

        let (status, applied) = call(
            &router,
            Method::POST,
            &format!("/api/edits/{id}/apply"),
            json!({ "trust": "edit" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let checkpoint = applied["checkpointId"].as_str().expect("checkpoint id");
        assert_eq!(applied["files"][0], "src/hello.txt");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "one\nTWO\n");

        let (status, checkpoints) =
            call(&router, Method::GET, "/api/checkpoints", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(checkpoints.as_array().expect("checkpoints").len(), 1);
        assert_eq!(checkpoints[0]["id"], checkpoint);

        let (status, restored) = call(
            &router,
            Method::POST,
            &format!("/api/checkpoints/{checkpoint}/restore"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(restored["restored"][0], "src/hello.txt");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "one\ntwo\n");
    }

    #[tokio::test]
    async fn rejects_unsafe_paths_and_propose_trust() {
        let workspace = Sandbox::new("reject");
        let state = AppState::try_new_in(workspace.0.clone()).expect("state");
        let router = Router::new().nest("/api", crate::routes::api(state));
        for path in ["../escape.txt", "/tmp/absolute.txt"] {
            let (status, _) = call(
                &router,
                Method::POST,
                "/api/edits/propose",
                proposal(path, "", "b"),
            )
            .await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (status, proposed) = call(
            &router,
            Method::POST,
            "/api/edits/propose",
            proposal("a.txt", "", "b"),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let id = proposed["id"].as_str().expect("id");
        let (status, _) = call(
            &router,
            Method::POST,
            &format!("/api/edits/{id}/apply"),
            json!({ "trust": "propose" }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn full_replacement_creates_a_file_and_a_checkpoint() {
        let workspace = Sandbox::new("full");
        let state = AppState::try_new_in(workspace.0.clone()).expect("state");
        let router = Router::new().nest("/api", crate::routes::api(state));
        let proposal = json!({
            "id": "",
            "taskKey": "local:13",
            "summary": "Add a new note",
            "files": [{
                "path": "notes/new.txt",
                "hunks": [],
                "after": "first\nsecond\n",
            }],
        });
        let (status, proposed) = call(&router, Method::POST, "/api/edits/propose", proposal).await;
        assert_eq!(status, StatusCode::OK);
        let id = proposed["id"].as_str().expect("id");
        let (status, applied) = call(
            &router,
            Method::POST,
            &format!("/api/edits/{id}/apply"),
            json!({ "trust": "auto" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let file = workspace.0.join("notes/new.txt");
        assert_eq!(
            std::fs::read_to_string(&file).expect("new file"),
            "first\nsecond\n"
        );
        let checkpoint = applied["checkpointId"].as_str().expect("checkpoint id");
        let (status, restored) = call(
            &router,
            Method::POST,
            &format!("/api/checkpoints/{checkpoint}/restore"),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(restored["restored"][0], "notes/new.txt");
        assert_eq!(std::fs::read_to_string(&file).expect("restored file"), "");
    }
}
