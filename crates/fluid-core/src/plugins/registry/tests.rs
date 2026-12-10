use super::*;
use std::sync::Arc;

fn builtin() -> PluginManifest {
    PluginManifest {
        id: "opencode".into(),
        label: "opencode".into(),
        kind: PluginKind::Agent,
        version: "0.1.0".into(),
        capabilities: vec!["run".into()],
        config: None,
        runtime: PluginRuntime::Process,
        host: PluginHost::Server,
        entry: String::new(),
        permissions: Vec::new(),
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: None,
    }
}

fn of(id: &str, kind: PluginKind, runtime: PluginRuntime) -> PluginManifest {
    PluginManifest {
        id: id.into(),
        kind,
        runtime,
        ..builtin()
    }
}

#[test]
fn registry_groups_ids_by_port() {
    let mut registry = PluginRegistry::default();
    registry
        .register(builtin(), PluginSource::Builtin)
        .expect("agent");
    registry
        .register(
            of("structure", PluginKind::Analysis, PluginRuntime::Native),
            PluginSource::Builtin,
        )
        .expect("analysis");
    assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
    assert_eq!(registry.ids(PluginKind::Analysis), ["structure"]);
    assert!(registry.ids(PluginKind::Tools).is_empty());
}

#[test]
fn each_port_accepts_exactly_the_runtimes_of_the_decision_table() {
    use PluginRuntime::{Native, Process, Wasm, Web};
    let table = [
        (PluginKind::Workspace, vec![Native]),
        (PluginKind::Analysis, vec![Native, Process, Wasm]),
        (PluginKind::View, vec![Web]),
        (PluginKind::Agent, vec![Process]),
        (PluginKind::Forge, vec![Native, Process]),
        (PluginKind::Tools, vec![Process]),
    ];
    assert_eq!(table.len(), PluginKind::ALL.len());
    for (kind, accepted) in table {
        for runtime in [Web, Wasm, Native, Process] {
            let mut registry = PluginRegistry::default();
            let result = registry.register(of("x", kind, runtime), PluginSource::Installed);
            assert_eq!(
                result.is_ok(),
                accepted.contains(&runtime),
                "{kind:?} {runtime:?}"
            );
            assert_eq!(kind.accepts(runtime), accepted.contains(&runtime));
            if let Err(error) = result {
                assert_eq!(error.code(), PluginRefusalCode::RuntimeNotAccepted);
            }
        }
    }
}

#[test]
fn removed_kinds_are_not_parsed() {
    for kind in ["language", "narrative", "editor"] {
        let json = format!(r#"{{"id":"x","label":"X","kind":"{kind}","version":"1"}}"#);
        assert!(
            serde_json::from_str::<PluginManifest>(&json).is_err(),
            "{kind}"
        );
    }
    for kind in ["workspace", "analysis", "view", "agent", "forge", "tools"] {
        let json = format!(r#"{{"id":"x","label":"X","kind":"{kind}","version":"1"}}"#);
        assert!(
            serde_json::from_str::<PluginManifest>(&json).is_ok(),
            "{kind}"
        );
    }
}

#[test]
fn a_duplicate_id_is_refused_even_across_ports() {
    let mut registry = PluginRegistry::default();
    registry
        .register(builtin(), PluginSource::Builtin)
        .expect("first");
    let again = registry.register(
        of("opencode", PluginKind::Tools, PluginRuntime::Process),
        PluginSource::Installed,
    );
    assert_eq!(
        again,
        Err(PluginRegistryError::DuplicateId {
            id: "opencode".into()
        })
    );
    assert_eq!(registry.all_manifests().len(), 1);
}

struct StubAgent;

impl crate::AgentPort for StubAgent {
    fn manifest(&self) -> PluginManifest {
        builtin()
    }

    fn run<'a>(
        &'a self,
        _request: &'a crate::AgentRequest,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<crate::AgentResponse, PluginError>> + Send + 'a,
        >,
    > {
        Box::pin(async { Err(PluginError::new("stub", "not runnable")) })
    }
}

fn stub() -> PortHandle {
    PortHandle::Agent(Arc::new(StubAgent))
}

#[test]
fn a_bound_implementation_is_returned_through_its_typed_accessor() {
    let mut registry = PluginRegistry::default();
    registry
        .register_bound(builtin(), PluginSource::Builtin, stub())
        .expect("bound");
    registry
        .register(
            of("claude", PluginKind::Agent, PluginRuntime::Process),
            PluginSource::Installed,
        )
        .expect("unbound");
    assert!(registry.agent("opencode").is_some());
    assert!(registry.is_bound("opencode") && !registry.is_bound("claude"));
    assert!(registry.agent("claude").is_none());
    assert!(registry.agent("absent").is_none());
    // An agent is never handed out as a forge.
    assert!(registry.forge("opencode").is_none());
}

#[test]
fn a_handle_of_another_port_is_refused_at_bind_time() {
    let mut registry = PluginRegistry::default();
    let forge = of("forge:x", PluginKind::Forge, PluginRuntime::Native);
    let mismatch = PluginRegistryError::HandleMismatch {
        id: "forge:x".into(),
        kind: PluginKind::Forge,
        handle: PluginKind::Agent,
    };
    assert_eq!(
        registry.register_bound(forge.clone(), PluginSource::Builtin, stub()),
        Err(mismatch.clone())
    );
    assert!(registry.manifest("forge:x").is_none(), "nothing registered");
    registry
        .register(forge, PluginSource::Builtin)
        .expect("register");
    assert_eq!(registry.bind("forge:x", stub()), Err(mismatch));
    assert!(!registry.is_bound("forge:x"));
}

#[test]
fn only_builtin_agents_may_be_native() {
    let native_agent = of("fake", PluginKind::Agent, PluginRuntime::Native);
    let mut registry = PluginRegistry::default();
    assert_eq!(
        registry
            .register(native_agent.clone(), PluginSource::Installed)
            .map_err(|error| error.code()),
        Err(PluginRefusalCode::RuntimeNotAccepted)
    );
    assert!(
        registry
            .register(native_agent, PluginSource::Builtin)
            .is_ok()
    );
    for kind in [PluginKind::Tools, PluginKind::View, PluginKind::Workspace] {
        let other = of("o", kind, PluginRuntime::Wasm);
        assert!(
            PluginRegistry::default()
                .register(other, PluginSource::Builtin)
                .is_err()
        );
    }
}

#[test]
fn bind_attaches_to_a_registered_manifest_and_refuses_an_unknown_id() {
    let mut registry = PluginRegistry::default();
    registry
        .register(builtin(), PluginSource::Builtin)
        .expect("register");
    registry.bind("opencode", stub()).expect("bind");
    assert!(registry.is_bound("opencode"));
    assert_eq!(
        registry.bind("ghost", stub()),
        Err(PluginRegistryError::UnknownPlugin { id: "ghost".into() })
    );
}

fn file(path: &str, text: &str) -> crate::ReviewTabPluginFile {
    crate::ReviewTabPluginFile {
        path: path.into(),
        contents: Ok(text.into()),
    }
}

#[test]
fn builtin_and_installed_manifests_load_through_the_same_registry() {
    let mut registry = PluginRegistry::default();
    registry
        .register_bound(builtin(), PluginSource::Builtin, stub())
        .expect("builtin");
    let refused = registry.load_installed(&[
        file(
            ".fluid/plugins/lint/plugin.json",
            r#"{"id":"lint","label":"Lint","kind":"analysis","version":"1.0.0","runtime":"wasm","entry":"lint.wasm"}"#,
        ),
        file(
            ".fluid/plugins/docs/plugin.json",
            r#"{"id":"docs","label":"Docs","kind":"tools","version":"1.0.0","runtime":"process","entry":"docs-mcp"}"#,
        ),
        file(
            ".fluid/plugins/legacy/plugin.json",
            r#"{"id":"legacy","version":"1.0.0","title":"Legacy","kind":"changes","capabilities":["diff:read"]}"#,
        ),
    ]);
    assert!(refused.is_empty(), "{refused:?}");
    let view = registry.view(refused);
    assert_eq!(view.ports.len(), 6);
    let listed = |kind: PluginKind| {
        let port = view
            .ports
            .iter()
            .find(|port| port.kind == kind)
            .expect("port");
        port.plugins
            .iter()
            .map(|entry| (entry.manifest.id.as_str(), entry.source, entry.bound))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        listed(PluginKind::Agent),
        [("opencode", PluginSource::Builtin, true)]
    );
    assert_eq!(
        listed(PluginKind::Analysis),
        [("lint", PluginSource::Installed, false)]
    );
    assert_eq!(
        listed(PluginKind::Tools),
        [("docs", PluginSource::Installed, false)]
    );
    assert_eq!(
        listed(PluginKind::View),
        [("legacy", PluginSource::Installed, false)]
    );
    let legacy = registry.manifest("legacy").expect("legacy");
    assert_eq!(legacy.runtime, PluginRuntime::Web);
    assert_eq!(legacy.capabilities, ["diff:read"]);
}

#[test]
fn refused_installed_manifests_carry_a_typed_code_and_do_not_stop_the_others() {
    let mut registry = PluginRegistry::default();
    registry
        .register(builtin(), PluginSource::Builtin)
        .expect("builtin");
    let unreadable = crate::ReviewTabPluginFile {
        path: "a".into(),
        contents: Err("denied".into()),
    };
    let refused = registry.load_installed(&[
        unreadable,
        file("b", "{not json"),
        file(
            "c",
            r#"{"id":" ","label":"X","kind":"agent","version":"1","runtime":"process"}"#,
        ),
        file(
            "d",
            r#"{"id":"web-agent","label":"X","kind":"agent","version":"1","runtime":"web"}"#,
        ),
        file(
            "e",
            r#"{"id":"opencode","label":"X","kind":"tools","version":"1","runtime":"process"}"#,
        ),
        file(
            "f",
            r#"{"id":"x","label":"X","kind":"language","version":"1"}"#,
        ),
        file(
            "g",
            r#"{"id":"ok","label":"Ok","kind":"forge","version":"1","runtime":"process"}"#,
        ),
    ]);
    let codes: Vec<_> = refused.iter().map(|r| (r.path.as_str(), r.code)).collect();
    assert_eq!(
        codes,
        [
            ("a", PluginRefusalCode::Unreadable),
            ("b", PluginRefusalCode::InvalidJson),
            ("c", PluginRefusalCode::InvalidManifest),
            ("d", PluginRefusalCode::RuntimeNotAccepted),
            ("e", PluginRefusalCode::DuplicateId),
            ("f", PluginRefusalCode::InvalidManifest),
        ]
    );
    assert_eq!(registry.ids(PluginKind::Forge), ["ok"]);
}

#[test]
fn the_shared_registry_fixture_matches_the_rust_wire_types() {
    let text = include_str!("../../../../../fixtures/contracts/plugin-registry.json");
    let value: serde_json::Value = serde_json::from_str(text).expect("fixture json");
    let view: PluginRegistryView = serde_json::from_value(value.clone()).expect("view");
    let kinds: Vec<_> = view.ports.iter().map(|port| port.kind).collect();
    assert_eq!(kinds, PluginKind::ALL);
    for port in &view.ports {
        assert_eq!(port.runtimes, port.kind.accepted_runtimes());
    }
    assert_eq!(view.refused[0].code, PluginRefusalCode::RuntimeNotAccepted);
    assert_eq!(serde_json::to_value(&view).expect("serialize"), value);
}

#[test]
fn the_shared_tool_servers_fixture_matches_the_rust_wire_types() {
    let text = include_str!("../../../../../fixtures/contracts/tool-servers.json");
    let value: serde_json::Value = serde_json::from_str(text).expect("fixture json");
    let view: crate::ToolServersView = serde_json::from_value(value.clone()).expect("view");
    assert_eq!(view.servers[0].plugin_id, "pharo");
    assert!(view.refusal.is_some());
    assert_eq!(serde_json::to_value(&view).expect("serialize"), value);
}

#[test]
fn a_tools_handle_binds_only_to_a_tools_manifest_and_unbound_reasons_clear_on_bind() {
    struct Stub;
    impl crate::ToolsPort for Stub {
        fn manifest(&self) -> PluginManifest {
            of("t", PluginKind::Tools, PluginRuntime::Process)
        }
        fn declare(
            &self,
            _: &crate::Project,
        ) -> Result<Option<crate::ToolServerDecl>, crate::ToolsError> {
            Ok(None)
        }
    }
    let mut registry = PluginRegistry::default();
    let manifest = of("t", PluginKind::Tools, PluginRuntime::Process);
    registry
        .register(manifest, PluginSource::Installed)
        .expect("register");
    registry.note_unbound("t", "no command");
    let reason = |registry: &PluginRegistry| {
        registry.view(Vec::new()).ports[5].plugins[0]
            .unbound_reason
            .clone()
    };
    assert_eq!(reason(&registry).as_deref(), Some("no command"));
    registry
        .bind("t", PortHandle::Tools(Arc::new(Stub)))
        .expect("bind");
    assert_eq!(reason(&registry), None);
    assert_eq!(registry.tool_servers().len(), 1);
    let agent = of("a", PluginKind::Agent, PluginRuntime::Process);
    registry
        .register(agent, PluginSource::Installed)
        .expect("register");
    assert!(
        registry
            .bind("a", PortHandle::Tools(Arc::new(Stub)))
            .is_err()
    );
}

#[test]
fn older_manifests_default_to_native_builtin_metadata() {
    let manifest: PluginManifest =
        serde_json::from_str(r#"{"id":"fake","label":"Fake","kind":"agent","version":"0.1.0"}"#)
            .expect("deserialize");
    assert_eq!(
        (manifest.runtime, manifest.host, manifest.contract_version),
        (
            PluginRuntime::Native,
            PluginHost::Server,
            CURRENT_CONTRACT_VERSION
        )
    );
    assert_eq!(manifest.entry, "");
    assert!(manifest.permissions.is_empty() && manifest.slots.is_empty());
}

#[test]
fn invalid_runtime_host_and_permission_are_rejected() {
    for json in [
        r#"{"id":"x","label":"X","kind":"agent","version":"1","runtime":"electron"}"#,
        r#"{"id":"x","label":"X","kind":"agent","version":"1","host":"browser"}"#,
        r#"{"id":"x","label":"X","kind":"agent","version":"1","permissions":["files:all"]}"#,
    ] {
        assert!(
            serde_json::from_str::<PluginManifest>(json).is_err(),
            "{json}"
        );
    }
}

fn rejected(patch: impl FnOnce(&mut PluginManifest)) -> bool {
    let mut manifest = builtin();
    patch(&mut manifest);
    manifest.validate().is_err()
}

#[test]
fn validation_rejects_blank_fields_and_duplicate_lists() {
    assert!(builtin().validate().is_ok());
    assert!(rejected(|m| m.id = " ".into()));
    assert!(rejected(|m| m.label = " ".into()));
    assert!(rejected(|m| m.version = " ".into()));
    assert!(rejected(|m| m.entry = " ".into()));
    assert!(rejected(
        |m| m.permissions = vec![PluginPermission::WorkspaceRead; 2]
    ));
    assert!(rejected(|m| m.slots = vec!["task.card.badge".into(); 2]));
    assert!(rejected(|m| m.contract_version = 0));
    let mut registry = PluginRegistry::default();
    assert!(registry.register(builtin(), PluginSource::Builtin).is_ok());
    let blank = PluginManifest {
        id: " ".into(),
        ..builtin()
    };
    assert!(matches!(
        registry.register(blank, PluginSource::Builtin),
        Err(PluginRegistryError::Invalid(_))
    ));
    assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
}

#[test]
fn forge_manifests_register_on_the_forge_port_only() {
    use super::super::forge::{ForgeKind, forge_manifest, forge_write_manifest};

    let mut registry = PluginRegistry::default();
    registry
        .register(builtin(), PluginSource::Builtin)
        .expect("agent");
    registry
        .register(forge_manifest(ForgeKind::GitHub), PluginSource::Builtin)
        .expect("forge");
    assert_eq!(registry.ids(PluginKind::Forge), ["forge:github"]);
    assert_eq!(registry.ids(PluginKind::Agent), ["opencode"]);
    assert!(
        forge_write_manifest(ForgeKind::GitLab)
            .permissions
            .contains(&PluginPermission::ForgeWrite)
    );
}

#[test]
fn remove_builtin_drops_only_builtins() {
    let mut registry = PluginRegistry::default();
    registry
        .register(builtin(), PluginSource::Builtin)
        .expect("builtin");
    registry
        .register(
            of("extra", PluginKind::Analysis, PluginRuntime::Process),
            PluginSource::Installed,
        )
        .expect("installed");
    assert!(registry.remove_builtin("opencode"));
    assert!(!registry.remove_builtin("opencode"), "already gone");
    assert!(!registry.remove_builtin("extra"), "installed stays");
    assert_eq!(registry.ids(PluginKind::Analysis), ["extra"]);
}

#[test]
fn consumes_tags_is_optional_unique_and_read_from_json() {
    assert!(
        !builtin().consumes(PluginConsumes::Tags),
        "absent means not consumed"
    );
    let manifest: PluginManifest = serde_json::from_str(
        r#"{"id":"x","label":"X","kind":"analysis","version":"1","consumes":["tags"]}"#,
    )
    .expect("manifest");
    assert!(manifest.consumes(PluginConsumes::Tags));
    assert!(manifest.validate().is_ok());
    let twice = PluginManifest {
        consumes: vec![PluginConsumes::Tags, PluginConsumes::Tags],
        ..builtin()
    };
    assert!(twice.validate().is_err());
    let bad = serde_json::from_str::<PluginManifest>(
        r#"{"id":"x","label":"X","kind":"analysis","version":"1","consumes":["secrets"]}"#,
    );
    assert!(bad.is_err(), "an unknown service is refused");
}

fn section(id: &str, kinds: Option<Vec<&str>>) -> InspectSectionDecl {
    InspectSectionDecl {
        id: id.into(),
        title: "Title".into(),
        kinds: kinds.map(|kinds| kinds.into_iter().map(String::from).collect()),
    }
}

fn with_sections(sections: Vec<InspectSectionDecl>) -> PluginManifest {
    PluginManifest {
        inspect: Some(InspectCapability { sections }),
        ..builtin()
    }
}

#[test]
fn inspect_sections_validate_ids_titles_and_kinds() {
    let ok = with_sections(vec![
        section("edges", None),
        section("a_b-1", Some(vec!["method"])),
    ]);
    assert!(ok.validate().is_ok());
    assert!(builtin().inspect.is_none(), "the field is optional");
    for bad in [
        vec![section("edges", None), section("edges", None)],
        vec![section("Edges", None)],
        vec![section("", None)],
        vec![section("_x", None)],
        vec![section("a", Some(vec![]))],
        vec![section("a", Some(vec![" "]))],
        vec![InspectSectionDecl {
            title: " ".into(),
            ..section("a", None)
        }],
    ] {
        assert!(with_sections(bad.clone()).validate().is_err(), "{bad:?}");
    }
}

#[test]
fn inspect_reads_from_json_and_filters_by_kind() {
    let manifest: PluginManifest = serde_json::from_str(
        r#"{"id":"x","label":"X","kind":"analysis","version":"1","inspect":{"sections":[{"id":"s","title":"S","kinds":["method"]},{"id":"t","title":"T"}]}}"#,
    )
    .expect("manifest");
    let sections = manifest.inspect.expect("inspect").sections;
    assert!(sections[0].applies_to("method") && !sections[0].applies_to("struct"));
    assert!(sections[1].applies_to("anything"));
}
