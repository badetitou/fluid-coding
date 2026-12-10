//! The tag routes over a real project: a git repo with a Cargo workspace, and a scripted provider plugin.

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    http::{Method, StatusCode},
};
use fluid_core::{
    AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState,
    CURRENT_CONTRACT_VERSION, PluginConsumes, PluginHost, PluginKind, PluginManifest, PluginResult,
    PluginRuntime,
};
use serde_json::{Value, json};

use crate::{
    AppState, plugin_registry,
    routes::test_support::{get_on, write_on},
};

pub(super) const PROVIDER: &str = "hotspots";

pub(super) fn project() -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("fluid-tags-{nanos}-{}-{seq}", std::process::id()));
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    let manifest = json!({ "version": 1, "id": "tags-one", "name": "Tags", "repos": [{ "key": "app", "path": "." }] });
    fs::write(
        path.join(".fluid-coding/project.json"),
        manifest.to_string(),
    )
    .expect("manifest");
    fs::write(
        path.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .expect("root");
    for name in ["alpha", "beta"] {
        fs::create_dir_all(path.join(format!("crates/{name}/src"))).expect("crate");
        let package = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n");
        fs::write(path.join(format!("crates/{name}/Cargo.toml")), package).expect("manifest");
    }
    fs::write(
        path.join("crates/alpha/src/lib.rs"),
        "pub struct Graph;\npub fn add_edge() {}\npub fn find_all() { add_edge(); }\n",
    )
    .expect("alpha");
    fs::write(path.join("crates/beta/src/lib.rs"), "pub fn run() {}\n").expect("beta");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "init"]);
    path
}

/// An Analysis plugin that offers `hotspots.tags.provide` and can be told to fail.
#[derive(Default)]
pub(super) struct Provider {
    pub(super) fail: Arc<Mutex<bool>>,
    pub(super) entity: Arc<Mutex<String>>,
}

impl AnalysisPort for Provider {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: PROVIDER.into(),
            label: "Hotspots".into(),
            kind: PluginKind::Analysis,
            version: "1.0.0".into(),
            capabilities: Vec::new(),
            config: None,
            runtime: PluginRuntime::Native,
            host: PluginHost::Server,
            entry: String::new(),
            permissions: Vec::new(),
            slots: Vec::new(),
            contract_version: CURRENT_CONTRACT_VERSION,
            consumes: vec![PluginConsumes::Tags],
            inspect: None,
        }
    }

    fn results(&self) -> Vec<String> {
        vec![format!("{PROVIDER}.tags.provide")]
    }

    fn run<'a>(&'a self, _request: AnalysisRequest) -> AnalysisFuture<'a> {
        let failing = *self.fail.lock().expect("flag");
        let entity = self.entity.lock().expect("entity").clone();
        Box::pin(async move {
            let state = if failing {
                AnalysisState::Failed
            } else {
                AnalysisState::Ready
            };
            let data = json!({ "provided": [{ "concept": "hot", "conceptName": "Hot", "scope": ["function"], "tag": "churn", "name": "High churn", "entities": [entity] }] });
            Ok(AnalysisOutput::Plugin(Box::new(PluginResult {
                state,
                data,
            })))
        })
    }
}

pub(super) async fn app_with(provider: Provider) -> (Router, PathBuf) {
    let path = project();
    let state = AppState::try_new_in(path.clone()).expect("state");
    let snapshot = plugin_registry::snapshot(
        Vec::new(),
        vec![Arc::new(provider)],
        plugin_registry::builtin_workspaces(),
        None,
    );
    *state.inner.plugins.write().await = Arc::new(snapshot);
    crate::model_service::start(&state).await;
    (crate::app(state), path)
}

pub(super) async fn ready(app: &Router) -> Value {
    for _ in 0..200 {
        let (status, body) = get_on(app, "/api/tags/report").await;
        if status == StatusCode::OK {
            return body;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the Model never became ready");
}

/// The Model key of the one function with this name, found through the rule preview.
pub(super) async fn key_of(app: &Router, name: &str) -> String {
    let rule = json!({ "spec": { "type": "name", "pattern": format!("^{name}$") }, "scope": ["function"] });
    let (_, found) = write_on(app, Method::POST, "/api/tags/preview", rule).await;
    found["sample"][0]["key"]
        .as_str()
        .expect("entity")
        .to_string()
}

pub(super) fn definitions() -> Value {
    json!({
        "version": 1,
        "concepts": [{ "id": "layer", "name": "Layer", "description": "", "scope": ["crate", "module", "type", "function"], "mode": "exclusive" }],
        "tags": [
            { "id": "domain", "conceptId": "layer", "name": "Domain", "color": "domain", "pattern": 0, "description": "", "generated": false,
              "rules": [{ "id": "r1", "enabled": true, "spec": { "type": "crate", "pattern": "alpha" } }] },
            { "id": "bad", "conceptId": "layer", "name": "Bad", "color": "storage", "pattern": 1, "description": "", "generated": false, "rules": [] }
        ],
        "assignments": [], "exclusions": [], "providers": []
    })
}

#[tokio::test]
async fn definitions_are_validated_then_written_to_the_project_file() {
    let (app, path) = app_with(Provider::default()).await;
    let (status, body) = get_on(&app, "/api/tags").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["definitions"]["concepts"], json!([]));
    assert_eq!(body["crates"], json!(["alpha", "beta"]));
    assert_eq!(
        body["consumers"],
        json!([{ "id": PROVIDER, "label": "Hotspots", "enabled": true }])
    );

    let mut invalid = definitions();
    invalid["tags"][0]["rules"][0]["spec"] = json!({ "type": "name", "pattern": "(" });
    let (status, body) = write_on(&app, Method::PUT, "/api/tags", invalid).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["code"], "tags_invalid");
    assert_eq!(body["errors"][0]["code"], "invalid_regex");
    assert_eq!(body["errors"][0]["subject"], "r1");
    assert!(!path.join(".fluid/tags.json").exists(), "nothing written");

    let (status, body) = write_on(&app, Method::PUT, "/api/tags", definitions()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["definitions"]["tags"][0]["id"], "domain");
    let stored: Value =
        serde_json::from_str(&fs::read_to_string(path.join(".fluid/tags.json")).expect("file"))
            .expect("json");
    assert_eq!(stored["concepts"][0]["id"], "layer");
}

#[tokio::test]
async fn resolve_reports_origins_and_assignments_and_exclusions_change_them() {
    let (app, _path) = app_with(Provider::default()).await;
    write_on(&app, Method::PUT, "/api/tags", definitions()).await;
    ready(&app).await;
    let (_, report) = get_on(&app, "/api/tags/report").await;
    let alpha = report["concepts"][0]["tags"][0].clone();
    assert_eq!(alpha["tagId"], "domain");
    assert!(alpha["carriers"].as_u64().unwrap_or(0) >= 3, "{report}");

    let add_edge = key_of(&app, "add_edge").await;
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/resolve",
        json!({ "keys": [add_edge, "no/such/key"] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["tags"][&add_edge][0],
        json!({ "tagId": "domain", "conceptId": "layer", "origin": "inherited" })
    );
    assert!(body["tags"].get("no/such/key").is_none());

    let assign =
        |action: &str, tag: &str| json!({ "action": action, "tagId": tag, "entity": add_edge });
    let (status, _) = write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("assign", "bad"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/resolve",
        json!({ "keys": [add_edge] }),
    )
    .await;
    assert_eq!(
        body["tags"][&add_edge][0]["origin"], "own",
        "manual beats the inherited tag"
    );
    assert_eq!(body["tags"][&add_edge][0]["tagId"], "bad");

    write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("unassign", "bad"),
    )
    .await;
    write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("exclude", "domain"),
    )
    .await;
    let (_, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/resolve",
        json!({ "keys": [add_edge] }),
    )
    .await;
    assert_eq!(
        body["tags"][&add_edge],
        json!([]),
        "an exclusion cuts the inherited tag"
    );

    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/assignments",
        assign("assign", "ghost"),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"][0]["code"], "unknown_tag");
}

#[tokio::test]
async fn a_rule_preview_counts_samples_and_reports_a_bad_pattern_as_data() {
    let (app, _path) = app_with(Provider::default()).await;
    ready(&app).await;
    let rule = |spec: Value| json!({ "spec": spec, "scope": ["function"] });
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/preview",
        rule(json!({ "type": "name", "pattern": "^find_" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["count"], 1);
    assert_eq!(body["sample"][0]["name"], "find_all");
    let (status, body) = write_on(
        &app,
        Method::POST,
        "/api/tags/preview",
        rule(json!({ "type": "path", "pattern": "a{b" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "a bad pattern is data: {body}");
    assert_eq!(body["error"]["code"], "invalid_glob");
}
