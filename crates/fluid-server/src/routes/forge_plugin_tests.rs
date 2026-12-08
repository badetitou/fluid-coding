//! The Forge port is the seam (ADR-0064 R4d): a fake plugin registered in the registry snapshot
//! answers the forge routes end to end, receives the account's credentials for the call, and an
//! operation it does not offer comes back as a typed 422, not a panic.

use std::{
    fs,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::http::{Method, StatusCode};
use fluid_core::{
    ForgeCredentials, ForgeFuture, ForgeKind, ForgePort, ForgeReviewState, ForgeReviewSummary,
    PluginManifest, Task, forge_manifest,
};
use serde_json::{Value, json};

use super::test_support::write_on;
use crate::{AppState, plugin_registry};

const TOKEN: &str = "fake-forge-token-1234";

/// A forge that lists one review and offers nothing else.
#[derive(Default)]
struct FakeForge {
    seen: Arc<Mutex<Vec<ForgeCredentials>>>,
}

impl ForgePort for FakeForge {
    fn manifest(&self) -> PluginManifest {
        let mut manifest = forge_manifest(self.kind());
        manifest.label = "Fake forge".into();
        manifest
    }

    fn kind(&self) -> ForgeKind {
        ForgeKind::GitHub
    }

    fn repository_slug(&self, _remote: &str) -> Option<String> {
        None
    }

    fn issue_task(&self, _slug: &str, _issue: &Value) -> Option<Task> {
        None
    }

    fn list_reviews<'a>(
        &'a self,
        credentials: &'a ForgeCredentials,
        _state: Option<ForgeReviewState>,
    ) -> ForgeFuture<'a, Vec<ForgeReviewSummary>> {
        Box::pin(async move {
            if let Ok(mut seen) = self.seen.lock() {
                seen.push(credentials.clone());
            }
            Ok(vec![ForgeReviewSummary {
                id: "github:fake/repo#1".into(),
                account_id: credentials.account_id.clone(),
                kind: ForgeKind::GitHub,
                title: "From the fake plugin".into(),
                author: "fake".into(),
                state: ForgeReviewState::Open,
                source_branch: "work".into(),
                target_branch: "main".into(),
                draft: false,
                url: "https://example.test/fake/repo/pull/1".into(),
                updated_at: "2026-12-04T00:00:00Z".into(),
            }])
        })
    }
}

async fn state_with(fake: FakeForge) -> (AppState, std::path::PathBuf) {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let workspace =
        std::env::temp_dir().join(format!("fluid-forge-plugin-{nanos}-{}", std::process::id()));
    fs::create_dir_all(&workspace).expect("workspace");
    let state = AppState::try_new_in(workspace.clone()).expect("state");
    let analyses = crate::analysis_plugins::builtin_analyses(
        &state.inner.model,
        &state.inner.structure,
        &state.inner.ai_review,
    );
    let snapshot = plugin_registry::snapshot(
        vec![Arc::new(fake)],
        analyses,
        plugin_registry::builtin_workspaces(),
        None,
    );
    *state.inner.plugins.write().await = Arc::new(snapshot);
    (state, workspace)
}

#[tokio::test]
async fn a_registered_forge_plugin_answers_the_forge_route() {
    let fake = FakeForge::default();
    let seen = fake.seen.clone();
    let (state, workspace) = state_with(fake).await;
    let app = crate::app(state);

    let (status, account) = write_on(
        &app,
        Method::POST,
        "/api/forge",
        json!({ "kind": "addAccount", "input": {
            "kind": "github", "label": "Fake", "username": "alice", "token": TOKEN,
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let account_id = account["account"]["id"].as_str().expect("id").to_string();

    let (status, reviews) = write_on(
        &app,
        Method::POST,
        "/api/forge",
        json!({ "kind": "listReviews", "accountId": account_id }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(reviews["reviews"][0]["title"], "From the fake plugin");
    assert!(!reviews.to_string().contains(TOKEN));

    let seen = seen.lock().expect("seen");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].account_id, account_id);
    assert_eq!(seen[0].token, TOKEN);
    assert!(!format!("{:?}", seen[0]).contains(TOKEN));
    drop(seen);
    let _ = fs::remove_dir_all(workspace);
}

#[tokio::test]
async fn an_operation_the_plugin_does_not_offer_is_a_typed_refusal() {
    let (state, workspace) = state_with(FakeForge::default()).await;
    let app = crate::app(state);

    let (status, body) = write_on(&app, Method::POST, "/api/forge/github/device", json!({})).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body.to_string()
            .contains("forge:github does not support device sign-in"),
        "{body}"
    );

    let (status, _) = write_on(&app, Method::POST, "/api/forge/gitlab/device", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "gitlab is not registered");

    let (status, _) = write_on(&app, Method::POST, "/api/forge/nowhere/device", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let _ = fs::remove_dir_all(workspace);
}
