use std::fs;

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::DefaultBodyLimit,
    http::{Request, StatusCode, header},
    routing::post,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{MAX_OTLP_BYTES, RunTelemetry, ingest, otlp, otlp::MAX_VALUE_CHARS, parse, spans};
use crate::{
    AppState,
    settings::{CaptureLevel, CaptureLevels, GeneralSettings},
};

pub(super) fn all_levels() -> CaptureLevels {
    [
        CaptureLevel::Messages,
        CaptureLevel::ToolArgs,
        CaptureLevel::Results,
    ]
    .into_iter()
    .collect()
}

pub(super) fn batch() -> Value {
    json!({
      "resourceSpans": [{
        "resource": { "attributes": [{ "key": "service.name", "value": { "stringValue": "opencode" } }] },
        "scopeSpans": [{ "spans": [{
          "traceId": "0af7651916cd43dd8448eb211c80319c",
          "spanId": "b7ad6b7169203331",
          "parentSpanId": "0000000000000001",
          "name": "chat opencode",
          "startTimeUnixNano": "1760000000000000000",
          "endTimeUnixNano": "1760000000500000000",
          "status": { "code": 2 },
          "attributes": [
            { "key": "operation.name", "value": { "stringValue": "chat" } },
            { "key": "gen_ai.provider.name", "value": { "stringValue": "opencode" } },
            { "key": "conversation.id", "value": { "stringValue": "chat-1" } },
            { "key": "gen_ai.session.id", "value": { "stringValue": "agent-9" } },
            { "key": "usage.input_tokens", "value": { "intValue": "12" } },
            { "key": "usage.output_tokens", "value": { "intValue": 7 } },
            { "key": "error.type", "value": { "stringValue": "timeout" } },
            { "key": "gen_ai.prompt", "value": { "stringValue": "secret prompt" } },
            { "key": "gen_ai.tool.call.arguments", "value": { "stringValue": "secret args" } }
          ],
          "events": [{ "name": "exception", "attributes": [
            { "key": "exception.type", "value": { "stringValue": "timeout" } }
          ] }]
        }] }]
      }]
    })
}

#[test]
fn maps_the_pinned_genai_subset_and_sorts_raw_attributes() {
    let request = parse(&serde_json::to_vec(&batch()).expect("encode")).expect("parse");
    let spans = spans(&request, &CaptureLevels::new());
    assert_eq!(spans.len(), 1);
    let span = &spans[0];
    assert_eq!(span.span_id, "b7ad6b7169203331");
    assert_eq!(span.parent_span_id.as_deref(), Some("0000000000000001"));
    assert_eq!(span.operation, "chat");
    assert_eq!(span.conversation_id.as_deref(), Some("chat-1"));
    assert_eq!(span.session_id.as_deref(), Some("agent-9"));
    assert_eq!(span.start_ms, 1_760_000_000_000);
    assert_eq!(span.duration_ms, 500);
    assert_eq!(span.error_type.as_deref(), Some("timeout"));
    assert_eq!(span.tokens.as_ref().expect("tokens").input, 12);
    assert_eq!(span.tokens.as_ref().expect("tokens").output, 7);
    assert!(span.content_ref.is_none(), "content is off by default");
    assert!(
        !span.attributes.iter().any(
            |attribute| attribute.key.contains("prompt") || attribute.key.contains("arguments")
        ),
        "content attributes are redacted"
    );
    let keys = span
        .attributes
        .iter()
        .map(|attribute| attribute.key.as_str())
        .collect::<Vec<_>>();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(keys, sorted, "raw attributes are deterministic");
}

#[test]
fn content_opt_in_caps_values_and_missing_fields_are_tolerated() {
    let request = parse(&serde_json::to_vec(&batch()).expect("encode")).expect("parse");
    let mapped = spans(&request, &all_levels());
    assert!(mapped[0].content_ref.is_some());
    assert!(
        mapped[0]
            .attributes
            .iter()
            .any(|attribute| attribute.key == "gen_ai.prompt")
    );

    let empty = parse(br#"{"resourceSpans":[{"scopeSpans":[{"spans":[{}]}]}]}"#).expect("minimal");
    let span = &spans(&empty, &CaptureLevels::new())[0];
    assert_eq!(span.operation, "unknown");
    assert_eq!(span.span_id, "span-1");
    assert!(span.tokens.is_none());
    assert!(span.attributes.is_empty());

    let long = format!("x{}", "y".repeat(MAX_VALUE_CHARS + 50));
    let encoded = serde_json::to_vec(
        &json!({"resourceSpans":[{"scopeSpans":[{"spans":[{"attributes":[
          {"key":"gen_ai.prompt","value":{"stringValue": long}}
        ]}]}]}]}),
    )
    .expect("encode");
    let capped_request = parse(&encoded).expect("parse");
    let capped_span = &spans(&capped_request, &all_levels())[0];
    assert!(
        capped_span
            .attributes
            .iter()
            .all(|attribute| attribute.value.chars().count() <= MAX_VALUE_CHARS)
    );
    assert!(
        capped_span
            .attributes
            .iter()
            .any(|attribute| attribute.value.ends_with("[truncated]")),
        "a cut value is marked"
    );
}

#[test]
fn spawn_env_defaults_to_metadata_only() {
    let settings = GeneralSettings::default();
    let telemetry = RunTelemetry::new(&settings, 4310, "chat-1");
    let mut env = telemetry.env("claude");
    assert_eq!(
        env.get("OTEL_EXPORTER_OTLP_ENDPOINT").map(String::as_str),
        Some("http://127.0.0.1:4310/_telemetry")
    );
    // The exporter appends `/v1/traces`; the joined URL must be the route the server mounts.
    let exported = format!(
        "{}/v1/traces",
        env.get("OTEL_EXPORTER_OTLP_ENDPOINT")
            .expect("endpoint is set")
    );
    assert_eq!(exported, "http://127.0.0.1:4310/_telemetry/v1/traces");
    assert_eq!(
        env.get("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL")
            .map(String::as_str),
        Some("http/json")
    );
    assert!(
        env.keys().all(|key| !key.starts_with("OTEL_LOG_")),
        "content flags stay absent by default: {env:?}"
    );
    assert!(!env.contains_key("OPENCODE_TRACEPARENT"));
    assert!(
        !env.contains_key("OTEL_RESOURCE_ATTRIBUTES"),
        "no conversation, no tag"
    );
    let tagged = telemetry.for_conversation(Some("chat-1")).env("claude");
    assert_eq!(
        tagged.get("OTEL_RESOURCE_ATTRIBUTES").map(String::as_str),
        Some("fluid.conversation.id=chat-1")
    );

    env = telemetry.env("opencode");
    let traceparent = env
        .get("OPENCODE_TRACEPARENT")
        .expect("opencode traceparent");
    assert!(traceparent.starts_with("00-"));
    assert_eq!(traceparent.len(), 55);

    let content = RunTelemetry::new(
        &GeneralSettings {
            capture_content: all_levels(),
            ..GeneralSettings::default()
        },
        4310,
        "chat-1",
    );
    let env = content.env("claude");
    assert_eq!(
        env.get("OTEL_LOG_USER_PROMPTS").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        env.get("OTEL_LOG_TOOL_DETAILS").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        env.get("OTEL_LOG_TOOL_CONTENT").map(String::as_str),
        Some("1")
    );

    let disabled = RunTelemetry::new(
        &GeneralSettings {
            session_tracing: false,
            ..GeneralSettings::default()
        },
        4310,
        "chat-1",
    );
    assert!(disabled.env("claude").is_empty());
}

async fn telemetry_router(state: AppState) -> Router {
    Router::new()
        .route(
            "/_telemetry/v1/traces",
            post(ingest).layer(DefaultBodyLimit::max(MAX_OTLP_BYTES + 1)),
        )
        .with_state(state)
}

#[tokio::test]
async fn receiver_appends_to_the_project_trace_store_and_rejects_huge_bodies() {
    let root = std::env::temp_dir().join(format!(
        "fluid-otlp-{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("workspace");
    let state = AppState::try_new_in(root.clone()).expect("state");
    let router = telemetry_router(state.clone()).await;

    let response = router
        .clone()
        .oneshot(
            Request::post("/_telemetry/v1/traces")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(serde_json::to_vec(&batch()).expect("encode")))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let spans = state
        .inner
        .traces
        .lock()
        .await
        .load_all()
        .expect("stored spans");
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].conversation_id.as_deref(), Some("chat-1"));

    let huge = Bytes::from(vec![b'x'; MAX_OTLP_BYTES + 1]);
    let response = router
        .oneshot(
            Request::post("/_telemetry/v1/traces")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(huge))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let bytes = to_bytes(response.into_body(), 1_000).await.expect("body");
    let body: Value = serde_json::from_slice(&bytes).expect("json");
    assert!(
        body["error"]
            .as_str()
            .is_some_and(|message| message.contains("OTLP batch"))
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn malformed_otlp_json_is_a_typed_bad_request() {
    let request = parse(b"not json").expect_err("invalid");
    assert!(!request.to_string().is_empty());
    assert!(otlp::spans(&parse(b"{}").expect("empty request"), &CaptureLevels::new()).is_empty());
}
