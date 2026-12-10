//! The provider side of the tag routes: a scripted Analysis plugin that can be told to fail.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::tags_tests::{PROVIDER, Provider, app_with, definitions, key_of, ready};
use crate::routes::test_support::{get_on, write_on};

#[tokio::test]
async fn a_provider_is_listed_recomputed_adopted_and_keeps_stale_tags_when_it_fails() {
    let provider = Provider::default();
    let (fail, entity) = (provider.fail.clone(), provider.entity.clone());
    let (app, _path) = app_with(provider).await;
    write_on(&app, Method::PUT, "/api/tags", definitions()).await;
    ready(&app).await;
    let run = key_of(&app, "run").await;
    *entity.lock().expect("entity") = run.clone();

    let (_, list) = get_on(&app, "/api/tags/providers").await;
    assert_eq!(list[0]["id"], PROVIDER);
    assert_eq!(list[0]["state"], "idle");
    let uri = format!("/api/tags/providers/{PROVIDER}/recompute");
    let (status, body) = write_on(&app, Method::POST, &uri, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["state"], "ok");
    assert_eq!(body["entityCount"], 1);
    let (_, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/resolve",
        json!({ "keys": [run] }),
    )
    .await;
    assert_eq!(body["tags"][&run][0]["tagId"], "hotspots:hot/churn");
    assert_eq!(body["tags"][&run][0]["origin"], "provided");

    *fail.lock().expect("flag") = true;
    let (_, body) = write_on(&app, Method::POST, &uri, json!({})).await;
    assert_eq!(body["state"], "failed", "{body}");
    assert!(
        body["computedAt"].is_number(),
        "the last good run is still dated"
    );
    let (_, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/resolve",
        json!({ "keys": [run] }),
    )
    .await;
    assert_eq!(
        body["tags"][&run][0]["origin"], "provided",
        "a failing provider keeps its stale tags"
    );

    let (_, off) = write_on(
        &app,
        Method::PUT,
        &format!("/api/tags/providers/{PROVIDER}"),
        json!({ "enabled": false }),
    )
    .await;
    assert_eq!(off["state"], "disabled");
    let (_, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/resolve",
        json!({ "keys": [run] }),
    )
    .await;
    assert_eq!(
        body["tags"][&run],
        json!([]),
        "a disabled provider applies nothing"
    );
    let (status, _) = write_on(&app, Method::POST, &uri, json!({})).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tags/providers/nobody/recompute",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    write_on(
        &app,
        Method::PUT,
        &format!("/api/tags/providers/{PROVIDER}"),
        json!({ "enabled": true }),
    )
    .await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/adopt",
        json!({ "tagId": "hotspots:hot/churn", "conceptId": "layer" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let adopted = body["definitions"]["tags"]
        .as_array()
        .expect("tags")
        .iter()
        .find(|t| t["id"] == "high-churn")
        .cloned();
    assert!(adopted.is_some(), "{body}");
    assert_eq!(body["definitions"]["assignments"][0]["entity"], run);
}
