use super::installed::bind_installed_agents;
use super::*;
use fluid_core::PluginRefusalCode;

fn file(path: &str, text: &str) -> ReviewTabPluginFile {
    ReviewTabPluginFile {
        path: path.into(),
        contents: Ok(text.into()),
    }
}

#[test]
fn a_forge_that_is_not_a_process_is_listed_unbound_with_a_reason() {
    // The two built-in forges are registered unbound here (no implementation passed) and native.
    let (mut registry, _) = builtin_registry(None, None);
    process::bind_installed_forges(&mut registry, &BTreeMap::new());
    for id in ["forge:github", "forge:gitlab"] {
        assert!(!registry.is_bound(id));
        let reason = registry.unbound_reason_of(id).unwrap_or_default();
        assert!(
            reason.contains("Native") && reason.contains("forge"),
            "{reason}"
        );
    }
}

#[test]
fn builtins_register_on_their_ports_with_agents_and_forges_bound() {
    let (registry, refused) = builtin_registry(None, None);
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        registry.ids(PluginKind::Agent),
        ["fake", "opencode", "claude-code", "codex"]
    );
    assert!(registry.agent("codex").is_some());
    assert_eq!(
        registry.ids(PluginKind::Forge),
        ["forge:github", "forge:gitlab"]
    );
    assert_eq!(
        registry.ids(PluginKind::Analysis),
        [
            "model",
            "structure",
            "linked-tests",
            "change-shape",
            "blast-radius",
            "ai-review"
        ]
    );
    assert_eq!(registry.ids(PluginKind::Tools), ["pharo"]);
    assert_eq!(registry.tool_servers().len(), 1, "pharo is bound");
    assert!(registry.agent("fake").is_some());
    assert!(registry.forge("forge:github").is_none(), "no service given");
    assert!(!registry.is_bound("structure"), "no analysis given");
    assert_eq!(
        registry.ids(PluginKind::View),
        [
            "changes",
            "analysis",
            "structure-matrix",
            "structure-graph",
            "change-shape-groups",
            "linked-tests-report",
            "blast-radius-annotations",
            "ai-review-findings"
        ]
    );
    for (id, analysis) in [
        ("structure-matrix", "structure"),
        ("structure-graph", "structure"),
        ("change-shape-groups", "change-shape"),
        ("linked-tests-report", "linked-tests"),
        ("blast-radius-annotations", "blast-radius"),
        ("ai-review-findings", "ai-review"),
    ] {
        assert!(!registry.is_bound(id), "{id} reads an unbound analysis");
        assert_eq!(
            registry.unbound_reason_of(id),
            Some(format!("analysis `{analysis}` is registered but not bound")),
            "{id}"
        );
    }
    assert!(registry.is_bound("analysis"), "sessions need no analysis");
    assert!(
        registry.is_bound("changes"),
        "a kernel source needs no analysis"
    );
}

#[test]
fn builtin_analyses_and_views_are_bound_when_the_analyses_are_given() {
    let (registry, refused) = build(None, &[]);
    assert!(refused.is_empty(), "{refused:?}");
    for id in [
        "model",
        "structure",
        "linked-tests",
        "change-shape",
        "blast-radius",
        "ai-review",
    ] {
        assert!(registry.analysis(id).is_some(), "{id}");
    }
    let structure = registry.analysis("structure").expect("structure");
    assert_eq!(
        structure.results(),
        ["structure.matrix", "structure.graph", "structure.impact"]
    );
    assert_eq!(
        registry.ids(PluginKind::View),
        [
            "changes",
            "analysis",
            "structure-matrix",
            "structure-graph",
            "change-shape-groups",
            "linked-tests-report",
            "blast-radius-annotations",
            "ai-review-findings"
        ]
    );
    for id in registry.ids(PluginKind::View) {
        let view = registry.resolved_view(id).expect(id);
        assert!(view.renderer.draws(&view.binding), "{id}");
    }
}

#[test]
fn installed_wasm_and_process_analyses_stay_listed_unbound() {
    let plugin = |id: &str, runtime: &str| {
        format!(
            r#"{{"id":"{id}","label":"{id}","kind":"analysis","version":"1.0.0","runtime":"{runtime}"}}"#
        )
    };
    let (registry, refused) = build(
        None,
        &[
            file(".fluid/plugins/w/plugin.json", &plugin("wasm-one", "wasm")),
            file(
                ".fluid/plugins/p/plugin.json",
                &plugin("proc-one", "process"),
            ),
        ],
    );
    assert!(refused.is_empty(), "{refused:?}");
    for id in ["wasm-one", "proc-one"] {
        assert!(!registry.is_bound(id), "{id}");
        assert!(registry.unbound_reason_of(id).is_some(), "{id}");
    }
}

#[test]
fn only_process_agents_are_bound_whatever_their_entry() {
    let mut registry = PluginRegistry::default();
    let mut manifest = agents::builtin_agents()[1].manifest();
    manifest.id = "native-agent".into();
    manifest.runtime = PluginRuntime::Native;
    registry
        .register(manifest, PluginSource::Builtin)
        .expect("builtin native agents are accepted");
    bind_installed_agents(&mut registry, &BTreeMap::new());
    assert!(registry.manifest("native-agent").is_some());
    assert!(!registry.is_bound("native-agent"));
}

#[tokio::test]
async fn rebuilds_are_serialized_so_an_older_one_cannot_land_after_a_newer_one() {
    let root = std::env::temp_dir().join(format!("fluid-refresh-order-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("workspace");
    let state = AppState::try_new_in(root.clone()).expect("state");
    let held = state.inner.plugins_refresh.lock().await;
    let waiting = {
        let state = state.clone();
        tokio::spawn(async move { refresh(&state, None).await })
    };
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert!(
        !waiting.is_finished(),
        "a rebuild waits for the one in progress"
    );
    drop(held);
    waiting
        .await
        .expect("rebuild finishes once the lock is free");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_plugin_root_is_the_workspace_root_not_a_repo_path() {
    let project: Project = serde_json::from_str(
        r#"{"id":"p","name":"P","workspaceRoot":"/work/p","activeRepo":"app",
            "repos":[{"key":"app","path":"sub"}]}"#,
    )
    .expect("project");
    assert_eq!(plugin_root(&project), PathBuf::from("/work/p"));
}

#[test]
fn an_installed_agent_with_a_command_is_bound_and_one_without_is_listed_unbound() {
    let (registry, refused) = build(
        None,
        &[
            file(
                ".fluid/plugins/extra/plugin.json",
                r#"{"id":"extra-agent","label":"Extra","kind":"agent","version":"1.0.0","runtime":"process","entry":"extra-acp","config":{"command":"extra-acp --stdio"}}"#,
            ),
            file(
                ".fluid/plugins/empty/plugin.json",
                r#"{"id":"empty-agent","label":"Empty","kind":"agent","version":"1.0.0","runtime":"process"}"#,
            ),
        ],
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert!(registry.agent("extra-agent").is_some());
    assert!(registry.manifest("empty-agent").is_some());
    assert!(!registry.is_bound("empty-agent"));
    assert_eq!(
        registry.manifest("extra-agent").map(|m| m.label.as_str()),
        Some("Extra"),
        "the bound agent keeps the installed manifest"
    );
}

#[test]
fn installed_manifests_join_unbound_and_a_bad_one_is_refused() {
    let (registry, refused) = build(
        None,
        &[
            file(
                ".fluid/plugins/lint/plugin.json",
                r#"{"id":"lint","label":"Lint","kind":"analysis","version":"1.0.0","runtime":"wasm"}"#,
            ),
            file(
                ".fluid/plugins/dup/plugin.json",
                r#"{"id":"fake","label":"Dup","kind":"tools","version":"1.0.0","runtime":"process"}"#,
            ),
        ],
    );
    assert_eq!(
        registry.ids(PluginKind::Analysis),
        [
            "model",
            "structure",
            "linked-tests",
            "change-shape",
            "blast-radius",
            "ai-review",
            "lint"
        ]
    );
    assert!(!registry.is_bound("lint"));
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].code, PluginRefusalCode::DuplicateId);
}

#[test]
fn switching_linked_tests_off_removes_it_and_leaves_the_other_analyses() {
    let off = BTreeSet::from(["linked-tests".to_string()]);
    let (registry, refused, _) = installed::build_in(
        None,
        Some(crate::analysis_plugins::standalone_analyses()),
        builtin_workspaces(),
        &off,
        &[],
        None,
        None,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        registry.ids(PluginKind::Analysis),
        [
            "model",
            "structure",
            "change-shape",
            "blast-radius",
            "ai-review"
        ]
    );
    assert!(registry.analysis("linked-tests").is_none());
    assert!(
        !registry
            .ids(PluginKind::View)
            .contains(&"linked-tests-report")
    );
    assert!(
        registry
            .ids(PluginKind::View)
            .contains(&"change-shape-groups")
    );
}

#[test]
fn switching_blast_radius_off_removes_it_and_leaves_the_other_analyses() {
    let off = BTreeSet::from(["blast-radius".to_string()]);
    let (registry, refused, _) = installed::build_in(
        None,
        Some(crate::analysis_plugins::standalone_analyses()),
        builtin_workspaces(),
        &off,
        &[],
        None,
        None,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        registry.ids(PluginKind::Analysis),
        [
            "model",
            "structure",
            "linked-tests",
            "change-shape",
            "ai-review"
        ]
    );
    assert!(registry.analysis("blast-radius").is_none());
}
