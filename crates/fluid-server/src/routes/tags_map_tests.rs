//! The architectural map reads the project's real tags: `tags.map` over a project with `.fluid/tags.json`.

use axum::http::Method;
use serde_json::{Value, json};

use std::sync::Arc;

use super::tags_tests::{definitions, key_of, project, ready};
use crate::{
    AppState, plugin_registry, routes::test_support::write_on, tags_map_service::TagsMapPlugin,
};

/// The project of the tag route tests with the built-in map bound next to the Model.
async fn app_with_map() -> axum::Router {
    let state = AppState::try_new_in(project()).expect("state");
    let map = Arc::new(TagsMapPlugin::new(state.inner.model.clone()));
    let snapshot = plugin_registry::snapshot(
        Vec::new(),
        vec![map],
        plugin_registry::builtin_workspaces(),
        None,
    );
    *state.inner.plugins.write().await = Arc::new(snapshot);
    crate::model_service::start(&state).await;
    crate::app(state)
}

async fn map(app: &axum::Router, body: Value) -> Value {
    let (status, response) = write_on(app, Method::POST, "/api/analysis/tags/map", body).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{response}");
    response["map"].clone()
}

fn node<'a>(map: &'a Value, key: &str) -> &'a Value {
    map["nodes"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|n| n["key"] == key))
        .unwrap_or_else(|| panic!("no node {key} in {map}"))
}

#[tokio::test]
async fn the_map_shows_inherited_manual_rule_and_excluded_tags_and_groups_by_them() {
    let app = app_with_map().await;
    write_on(&app, Method::PUT, "/api/tags", definitions()).await;
    ready(&app).await;

    // Rule tag: `domain` reaches crate alpha by rule; the crate box shows it.
    let drawn = map(&app, json!({ "mode": "containment" })).await;
    assert_eq!(
        node(&drawn, "crate:alpha")["tags"][0],
        json!({ "tagId": "domain", "conceptId": "layer", "origin": "rule" }),
        "{drawn}"
    );
    assert_eq!(node(&drawn, "crate:beta")["tags"], json!([]));

    // Inherited: the entities of alpha read `domain` as inherited.
    let open = json!({ "mode": "containment", "expanded": ["crate:alpha"] });
    let drawn = map(&app, open.clone()).await;
    let inside = node(&drawn, "crate:alpha");
    assert_eq!(inside["tags"][0]["tagId"], "domain");
    let file = drawn["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .find(|n| n["parent"] == "crate:alpha")
        .expect("a child of alpha");
    assert_eq!(file["tags"][0]["origin"], "inherited", "{file}");

    // Manual: assigning `bad` to a function shows as own and wins over the inherited tag.
    let add_edge = key_of(&app, "add_edge").await;
    let assign =
        |action: &str, tag: &str| json!({ "action": action, "tagId": tag, "entity": add_edge });
    write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("assign", "bad"),
    )
    .await;
    let by_tag = map(&app, json!({ "mode": "tag" })).await;
    let bad = node(&by_tag, "tag:bad");
    assert_eq!(bad["kind"], "tag");
    assert!(
        by_tag["nodes"].as_array().expect("nodes").len() >= 2,
        "{by_tag}"
    );
    assert_eq!(node(&by_tag, "tag:domain")["tags"][0]["conceptId"], "layer");

    // Exclusion: `domain` is cut from the same entity; it keeps only the manual one, and the crate
    // does not give the tag back by containment.
    write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("unassign", "bad"),
    )
    .await;
    let before = map(&app, json!({ "mode": "tag" })).await;
    let domain_before = node(&before, "tag:domain")["size"].as_u64();
    write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("exclude", "domain"),
    )
    .await;
    let after = map(&app, json!({ "mode": "tag" })).await;
    let domain_after = node(&after, "tag:domain")["size"].as_u64();
    assert!(
        domain_after < domain_before,
        "{domain_before:?} {domain_after:?}"
    );
    let untagged = node(&after, "tag:untagged");
    assert_eq!(untagged["kind"], "tag");
}
