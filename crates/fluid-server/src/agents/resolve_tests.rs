//! Resolving an agent through the registry: the manifest gives the command, the run gives the rest.

use std::collections::BTreeMap;

use axum::http::{Method, StatusCode};
use fluid_core::{AgentRequest, PluginRefusal, PluginRegistry, ReviewTabPluginFile, TrustMode};
use serde_json::json;

use super::resolve::{AgentError, RunContext};
use crate::{plugin_registry, routes::test_support::write_on, settings::model::GeneralSettings};

/// `resolve` with no installed-plugin directories, which most cases do not need.
fn resolve(
    registry: &PluginRegistry,
    settings: &GeneralSettings,
    id: &str,
    context: RunContext<'_>,
) -> Result<std::sync::Arc<dyn fluid_core::AgentPort>, AgentError> {
    super::resolve::resolve(registry, &BTreeMap::new(), settings, id, context)
}

fn resolve_default(
    registry: &PluginRegistry,
    settings: &GeneralSettings,
    context: RunContext<'_>,
) -> Result<std::sync::Arc<dyn fluid_core::AgentPort>, AgentError> {
    super::resolve::resolve_default(registry, &BTreeMap::new(), settings, context)
}

fn installed(text: &str) -> ReviewTabPluginFile {
    ReviewTabPluginFile {
        path: ".fluid/plugins/extra/plugin.json".into(),
        contents: Ok(text.into()),
    }
}

fn registry() -> (PluginRegistry, Vec<PluginRefusal>) {
    plugin_registry::build(
        None,
        &[
            installed(
                r#"{"id":"extra-agent","label":"Extra","kind":"agent","version":"1.0.0","runtime":"process","entry":"extra-acp"}"#,
            ),
            installed(
                r#"{"id":"empty-agent","label":"Empty","kind":"agent","version":"1.0.0","runtime":"process"}"#,
            ),
        ],
    )
}

fn context(model: Option<&str>) -> RunContext<'_> {
    RunContext {
        must_be_gated: false,
        cwd: None,
        tools: Vec::new(),
        telemetry_key: "chat-1",
        model,
    }
}

fn settings(default_agent: Option<&str>) -> GeneralSettings {
    GeneralSettings {
        default_agent: default_agent.map(str::to_string),
        ..GeneralSettings::default()
    }
}

#[test]
fn a_registered_agent_resolves_and_keeps_its_manifest() {
    let (registry, refused) = registry();
    assert!(refused.is_empty(), "{refused:?}");
    for id in ["fake", "opencode", "claude-code", "codex", "extra-agent"] {
        let agent = resolve(&registry, &settings(None), id, context(None)).expect(id);
        assert_eq!(agent.manifest().id, id);
    }
}

#[test]
fn an_unknown_or_unbound_agent_is_a_typed_refusal() {
    let (registry, _) = registry();
    let by = |id: &str| resolve(&registry, &settings(None), id, context(None)).err();
    assert_eq!(by("missing"), Some(AgentError::Unknown("missing".into())));
    assert_eq!(
        by("empty-agent"),
        Some(AgentError::Unbound("empty-agent".into()))
    );
    assert_eq!(
        by("structure"),
        Some(AgentError::Unbound("structure".into()))
    );
}

#[test]
fn a_bound_non_process_agent_other_than_fake_is_unbound() {
    use fluid_core::{AgentPort, PluginSource, PortHandle};
    use std::sync::Arc;
    let mut registry = PluginRegistry::default();
    let mut manifest = super::builtin_agents()[1].manifest();
    manifest.id = "native-agent".into();
    manifest.runtime = fluid_core::PluginRuntime::Native;
    let agent: Arc<dyn AgentPort> = Arc::new(super::FakeAgent);
    registry
        .register_bound(manifest, PluginSource::Builtin, PortHandle::Agent(agent))
        .expect("registered");
    let refused = resolve(&registry, &settings(None), "native-agent", context(None)).err();
    assert_eq!(refused, Some(AgentError::Unbound("native-agent".into())));
}

#[test]
fn the_default_agent_is_the_one_in_settings_and_its_failures_name_it() {
    let (registry, _) = registry();
    let with = |default: Option<&str>| {
        resolve_default(&registry, &settings(default), context(None)).map(|a| a.manifest().id)
    };
    assert_eq!(with(Some("codex")), Ok("codex".to_string()));
    assert_eq!(with(None), Err(AgentError::NoDefault));
    assert_eq!(
        with(Some("gone")),
        Err(AgentError::UnknownDefault("gone".into()))
    );
    assert_eq!(
        with(Some("empty-agent")),
        Err(AgentError::UnboundDefault("empty-agent".into()))
    );
}

#[test]
fn a_model_is_refused_for_an_agent_that_takes_none() {
    let (registry, _) = registry();
    let refused = resolve(&registry, &settings(None), "codex", context(Some("gpt-x"))).err();
    assert!(
        matches!(refused, Some(AgentError::InvalidModel(_))),
        "{refused:?}"
    );
    let installed = resolve(
        &registry,
        &settings(None),
        "extra-agent",
        context(Some("x")),
    )
    .err();
    assert!(matches!(installed, Some(AgentError::InvalidModel(_))));
    assert!(
        resolve(
            &registry,
            &settings(None),
            "claude-code",
            context(Some("opus"))
        )
        .is_ok()
    );
    let bad = resolve(
        &registry,
        &settings(None),
        "claude-code",
        context(Some("bad name")),
    )
    .err();
    assert!(matches!(bad, Some(AgentError::InvalidModel(_))));
}

fn python_available() -> bool {
    std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_ok()
}

/// A built-in agent runs through the ACP adapter with the command saved in General settings, not the
/// manifest's default (which is not installed here).
#[tokio::test]
async fn a_built_in_agent_runs_with_the_saved_command_override() {
    if !python_available() {
        eprintln!("skipped: python3 is not installed");
        return;
    }
    let (registry, _) = registry();
    let settings = GeneralSettings {
        commands: BTreeMap::from([("opencode".into(), super::scripted_agent_command("full"))]),
        ..GeneralSettings::default()
    };
    let agent = resolve(&registry, &settings, "opencode", context(None)).expect("resolved");
    let request = AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: Some("chat-1".into()),
        task_key: "local:12".into(),
        prompt: "Do the thing".into(),
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
    };
    let response = agent
        .run(&request)
        .await
        .expect("the scripted agent answers");
    assert!(!response.messages.is_empty() || !response.patches.is_empty());
}

/// An installed `process` agent in `.fluid/plugins/<id>/` runs through the ACP adapter. Its command is
/// a script in its own directory, so this also shows that a relative program resolves there and not
/// in the run's cwd, and that its `config.provider` does not pull in the saved `claude` command.
#[cfg(unix)]
#[tokio::test]
async fn an_installed_agent_runs_through_acp_from_its_own_directory() {
    use std::os::unix::fs::PermissionsExt;
    if !python_available() {
        eprintln!("skipped: python3 is not installed");
        return;
    }
    let root = std::env::temp_dir().join(format!("fluid-installed-agent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".fluid-coding")).expect("config");
    std::fs::write(
        root.join(".fluid-coding/project.json"),
        r#"{"version":1,"id":"copy","name":"Copy","repos":[{"key":"app","path":"."}]}"#,
    )
    .expect("project");
    let plugin = root.join(".fluid/plugins/scripted");
    std::fs::create_dir_all(&plugin).expect("plugin dir");
    std::fs::write(
        plugin.join("plugin.json"),
        json!({
            "id": "scripted-agent", "label": "Scripted", "kind": "agent", "version": "1.0.0",
            "runtime": "process",
            "config": { "command": "./run.sh", "provider": "claude" }
        })
        .to_string(),
    )
    .expect("manifest");
    let script = plugin.join("run.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nexec {}\n",
            super::scripted_agent_command("full")
        ),
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let elsewhere = std::env::temp_dir().join(format!("fluid-elsewhere-{}", std::process::id()));
    std::fs::create_dir_all(&elsewhere).expect("cwd");

    let state = crate::AppState::try_new_in(root.clone()).expect("state");
    let plugins = state.plugins().await;
    assert!(plugins.registry.is_bound("scripted-agent"));
    let settings = GeneralSettings {
        commands: BTreeMap::from([("claude".into(), "no-such-program --acp".into())]),
        ..GeneralSettings::default()
    };
    let run = |model| {
        let context = RunContext {
            must_be_gated: false,
            cwd: Some(super::Workdir::Project(elsewhere.clone())),
            tools: Vec::new(),
            telemetry_key: "chat-1",
            model,
        };
        super::resolve::resolve(
            &plugins.registry,
            &plugins.plugin_dirs,
            &settings,
            "scripted-agent",
            context,
        )
    };
    let refused = run(Some("opus")).err();
    assert!(
        matches!(refused, Some(AgentError::InvalidModel(_))),
        "{refused:?}"
    );
    let agent = run(None).expect("resolved");
    let request = AgentRequest {
        model: None,
        attachments: Vec::new(),
        conversation_id: Some("chat-1".into()),
        task_key: "local:12".into(),
        prompt: "Do the thing".into(),
        trust: TrustMode::Task,
        files: Vec::new(),
        brief: None,
    };
    let response = agent
        .run(&request)
        .await
        .expect("the installed agent answers");
    assert!(!response.messages.is_empty() || !response.patches.is_empty());
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(elsewhere);
}

#[tokio::test]
async fn starting_a_task_without_a_default_agent_is_a_typed_refusal_not_a_panic() {
    let root = std::env::temp_dir().join(format!("fluid-no-default-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("workspace");
    let app = crate::app(crate::AppState::try_new_in(root.clone()).expect("state"));
    let (status, body) =
        write_on(&app, Method::POST, "/api/tasks/local%3A12/start", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["code"], "noDefaultAgent");
    let _ = std::fs::remove_dir_all(root);
}

#[tokio::test]
async fn a_default_agent_the_registry_does_not_know_is_refused_by_name() {
    let root = std::env::temp_dir().join(format!("fluid-gone-default-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("workspace");
    let state = crate::AppState::try_new_in(root.clone()).expect("state");
    crate::settings::write(&state.inner.settings_path, &settings(Some("gone"))).expect("settings");
    let error = super::check_default(&state)
        .await
        .expect_err("unknown default");
    assert_eq!(error, AgentError::UnknownDefault("gone".into()));
    assert_eq!(error.code(), "unknownDefaultAgent");
    let _ = std::fs::remove_dir_all(root);
}
