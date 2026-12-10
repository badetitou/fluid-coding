use std::sync::Arc;

use super::*;
use crate::{ModelState, ModelStatus};

/// An analysis `demo` offering `demo.a`; it only answers the default `refresh` refusal.
struct Demo;

impl AnalysisPort for Demo {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "demo".into(),
            label: "Demo".into(),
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
            consumes: Vec::new(),
            inspect: None,
        }
    }

    fn results(&self) -> Vec<String> {
        vec!["demo.a".into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            Err(AnalysisError::UnknownResult {
                plugin: "demo".into(),
                result: request.result,
            })
        })
    }
}

fn view(id: &str, config: serde_json::Value) -> PluginManifest {
    PluginManifest {
        id: id.into(),
        label: id.into(),
        config: Some(config),
        ..builtin_view_manifests().remove(0)
    }
}

fn registry_with(views: Vec<PluginManifest>) -> PluginRegistry {
    let mut registry = PluginRegistry::default();
    registry
        .register_bound(
            Demo.manifest(),
            PluginSource::Builtin,
            PortHandle::Analysis(Arc::new(Demo)),
        )
        .expect("demo");
    for manifest in views {
        registry
            .register(manifest, PluginSource::Installed)
            .expect("view");
    }
    registry.bind_views();
    registry
}

fn reason(registry: &PluginRegistry, id: &str) -> String {
    assert!(!registry.is_bound(id), "{id} should be unbound");
    registry.unbound_reason_of(id).expect("a reason")
}

#[test]
fn builtin_views_read_what_their_renderer_draws() {
    for manifest in builtin_view_manifests() {
        let config: ViewConfig =
            serde_json::from_value(manifest.config.clone().expect("config")).expect("config");
        let renderer = config.renderer.expect("renderer");
        let binding = config.binding.expect("binding");
        // A typed renderer reads its one result; `plugin-result` names the result it draws.
        match renderer.reads() {
            Some(own) => assert_eq!(binding, own, "{}", manifest.id),
            None => assert!(renderer.draws(&binding), "{}", manifest.id),
        }
        assert_eq!(
            ReviewTabKind::reading(&binding),
            Some(renderer),
            "{}",
            manifest.id
        );
        assert_eq!(manifest.slots, [REVIEW_TAB_SLOT]);
    }
}

#[test]
fn a_binding_alone_picks_its_renderer_and_a_renderer_alone_its_binding() {
    let registry = registry_with(vec![
        view(
            "by-binding",
            serde_json::json!({"binding": {"analysis": "structure", "result": "graph"}}),
        ),
        view("by-renderer", serde_json::json!({"renderer": "changes"})),
    ]);
    // `structure` is not registered here, so the first stays unbound; the second needs no analysis.
    assert_eq!(
        reason(&registry, "by-binding"),
        "analysis `structure` is not registered"
    );
    let changes = registry.resolved_view("by-renderer").expect("bound");
    assert_eq!(changes.renderer, ReviewTabKind::Changes);
    assert_eq!(
        changes.binding,
        ViewBinding::Source {
            source: ViewSource::Diff
        }
    );
}

#[test]
fn unresolvable_views_stay_listed_with_a_reason() {
    let registry = registry_with(vec![
        view("neither", serde_json::json!({})),
        view(
            "unknown",
            serde_json::json!({"binding": {"analysis": "nope", "result": "x"}}),
        ),
        view(
            "no-result",
            serde_json::json!({"binding": {"analysis": "demo", "result": "zzz"}}),
        ),
        view(
            "mismatch",
            serde_json::json!({
                "renderer": "structure-matrix",
                "binding": {"analysis": "demo", "result": "a"}
            }),
        ),
        view(
            "plugin-no-binding",
            serde_json::json!({"renderer": "plugin-result"}),
        ),
        view(
            "plugin-on-source",
            serde_json::json!({
                "renderer": "plugin-result",
                "binding": {"source": "diff"}
            }),
        ),
        view("garbled", serde_json::json!({"renderer": "pie-chart"})),
    ]);
    assert_eq!(
        reason(&registry, "neither"),
        "it declares neither a renderer nor a binding"
    );
    assert_eq!(
        reason(&registry, "unknown"),
        "analysis `nope` is not registered"
    );
    assert_eq!(
        reason(&registry, "no-result"),
        "analysis `demo` offers no result `demo.zzz`"
    );
    assert_eq!(
        reason(&registry, "mismatch"),
        "renderer `structure-matrix` reads `structure.matrix`, not `demo.a`"
    );
    assert_eq!(
        reason(&registry, "plugin-no-binding"),
        "renderer `plugin-result` needs a binding to the analysis result it draws"
    );
    assert_eq!(
        reason(&registry, "plugin-on-source"),
        "renderer `plugin-result` reads `plugin analysis results`, not `diff`"
    );
    assert!(reason(&registry, "garbled").starts_with("its config is invalid"));
}

#[test]
fn a_plugin_result_is_drawn_by_plugin_result_and_a_builtin_one_keeps_its_own_renderer() {
    let registry = registry_with(vec![
        view(
            "by-binding",
            serde_json::json!({"binding": {"analysis": "demo", "result": "a"}}),
        ),
        view(
            "by-renderer",
            serde_json::json!({
                "renderer": "plugin-result",
                "binding": {"analysis": "demo", "result": "a"}
            }),
        ),
    ]);
    for id in ["by-binding", "by-renderer"] {
        let resolved = registry.resolved_view(id).expect(id);
        assert_eq!(resolved.renderer, ReviewTabKind::PluginResult, "{id}");
        assert_eq!(resolved.binding, ViewBinding::analysis("demo", "a"));
    }
    let analysis = ViewBinding::analysis;
    // The typed results keep their dedicated renderer; the plugin renderer refuses them.
    assert_eq!(
        ReviewTabKind::reading(&analysis("structure", "graph")),
        Some(ReviewTabKind::StructureGraph)
    );
    assert!(!ReviewTabKind::PluginResult.draws(&analysis("structure", "graph")));
    // A built-in result with no renderer at all stays undrawn, with the reason on the tab.
    for builtin in [
        ("model", "status"),
        ("model", "analysis"),
        ("structure", "impact"),
    ] {
        assert_eq!(
            ReviewTabKind::reading(&analysis(builtin.0, builtin.1)),
            None
        );
    }
    // A kernel source is never a plugin result.
    let diff = ViewBinding::Source {
        source: ViewSource::Diff,
    };
    assert!(!ReviewTabKind::PluginResult.draws(&diff));
    assert_eq!(ReviewTabKind::reading(&diff), Some(ReviewTabKind::Changes));
}

#[test]
fn the_review_bar_lists_every_slot_view_in_order_with_its_state() {
    let registry = registry_with(vec![
        view("ok", serde_json::json!({"renderer": "session-analysis"})),
        view("bad", serde_json::json!({})),
        PluginManifest {
            slots: vec!["other.slot".into()],
            ..view("elsewhere", serde_json::json!({"renderer": "changes"}))
        },
    ]);
    let bar = registry.review_tabs(Vec::new());
    let tabs: Vec<_> = bar
        .tabs
        .iter()
        .map(|tab| (tab.id.as_str(), tab.bound))
        .collect();
    assert_eq!(tabs, [("ok", true), ("bad", false)]);
    assert_eq!(bar.tabs[0].source, PluginSource::Installed);
    assert!(bar.tabs[1].unbound_reason.is_some());
}

#[test]
fn a_view_id_that_is_not_a_url_segment_is_unbound() {
    let registry = registry_with(vec![view(
        "Bad Id",
        serde_json::json!({"renderer": "changes"}),
    )]);
    assert_eq!(
        reason(&registry, "Bad Id"),
        "its id is not a valid review URL segment"
    );
}

#[test]
fn an_analysis_output_serializes_as_its_wire_type_and_reports_its_state() {
    let status = ModelStatus {
        state: ModelState::Indexing,
        generation: "model:1".into(),
        error_code: None,
        error: None,
        languages: Vec::new(),
        entities: 0,
        relations: 0,
        build_ms: 0,
        update_ms: None,
    };
    let output = AnalysisOutput::ModelStatus(Box::new(status.clone()));
    assert_eq!(output.state(), AnalysisState::Indexing);
    assert_eq!(
        serde_json::to_value(&output).expect("json"),
        serde_json::to_value(&status).expect("json")
    );
}

#[test]
fn the_shared_review_tabs_fixture_matches_the_rust_wire_types_and_the_builtins() {
    let text = include_str!("../../../../fixtures/contracts/review-tabs.json");
    let value: serde_json::Value = serde_json::from_str(text).expect("fixture json");
    let bar: ReviewTabsView = serde_json::from_value(value.clone()).expect("bar");
    assert_eq!(serde_json::to_value(&bar).expect("serialize"), value);
    let builtin: Vec<_> = bar
        .tabs
        .iter()
        .filter(|tab| tab.source == PluginSource::Builtin)
        .map(|tab| (tab.id.clone(), tab.renderer, tab.binding.clone()))
        .collect();
    let expected: Vec<_> = builtin_view_manifests()
        .iter()
        .map(|manifest| {
            let config: ViewConfig =
                serde_json::from_value(manifest.config.clone().expect("config")).expect("config");
            (manifest.id.clone(), config.renderer, config.binding)
        })
        .collect();
    assert_eq!(builtin, expected);
    assert!(
        bar.tabs
            .iter()
            .any(|tab| !tab.bound && tab.unbound_reason.is_some())
    );
}

#[test]
fn the_architectural_map_is_a_review_tab_bound_to_tags_map() {
    let manifest = builtin_view_manifests()
        .into_iter()
        .find(|manifest| manifest.id == "architectural-map")
        .expect("architectural-map");
    assert_eq!(manifest.slots, [REVIEW_TAB_SLOT]);
    assert_eq!(manifest.capabilities, ["analysis:read"]);
    let binding = ViewBinding::analysis("tags", "map");
    assert!(ReviewTabKind::ArchitecturalMap.draws(&binding));
    assert_eq!(
        ReviewTabKind::reading(&binding),
        Some(ReviewTabKind::ArchitecturalMap)
    );
    assert!(
        !ReviewTabKind::PluginResult.draws(&binding),
        "typed renderer owns tags.map"
    );
}

#[test]
fn the_built_in_tabs_name_the_analysis_they_read() {
    assert_eq!(
        builtin_views_reading("structure"),
        ["structure-matrix", "structure-graph"]
    );
    assert!(builtin_views_reading("model").is_empty());
}
