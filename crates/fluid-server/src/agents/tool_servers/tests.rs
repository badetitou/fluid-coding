use std::path::PathBuf;

use fluid_core::{PluginKind, PluginRegistry, Project, ReviewTabPluginFile, ToolsError};

use super::*;
use crate::plugin_registry;

pub(super) fn found(program: &str) -> Option<PathBuf> {
    Some(PathBuf::from(format!("/usr/local/bin/{program}")))
}

pub(super) fn project(extra: &str) -> Project {
    serde_json::from_str(&format!(
        r#"{{"id":"p","name":"P","workspaceRoot":"/work/p","activeRepo":"app",
            "repos":[{{"key":"app","path":"."}}]{extra}}}"#
    ))
    .expect("project")
}

pub(super) fn pharo(command: &str) -> Project {
    project(&format!(
        r#","kind":"pharo","pharoConfig":{{"mode":"plexus","command":{command},"project":"."}}"#
    ))
}

pub(super) fn registry() -> PluginRegistry {
    plugin_registry::builtin_registry(None, None).0
}

pub(crate) fn installed(path: &str, text: &str) -> ReviewTabPluginFile {
    ReviewTabPluginFile {
        path: path.into(),
        contents: Ok(text.into()),
    }
}

#[test]
fn a_local_project_declares_no_server() {
    let servers = resolve(&registry(), &project(""), |_| None).expect("no error");
    assert!(servers.is_empty());
}

#[test]
fn a_pharo_project_declares_plexus_from_the_default_config() {
    let servers = resolve(&registry(), &project(r#","kind":"pharo""#), found).expect("declared");
    assert_eq!(
        servers,
        [McpServerSpec {
            name: "pharo".into(),
            command: PathBuf::from("/usr/local/bin/npx"),
            args: ["--yes", "@evref-bl/plexus", "mcp", "--project", "."]
                .map(String::from)
                .to_vec(),
            env: Vec::new(),
        }]
    );
}

#[test]
fn the_configured_command_and_version_win() {
    let project = pharo(r#"["npx","--yes","@evref-bl/plexus@2.1.0","mcp","--project","img"]"#);
    let servers = resolve(&registry(), &project, found).expect("declared");
    assert_eq!(servers[0].args[1], "@evref-bl/plexus@2.1.0");
    assert_eq!(servers[0].args[4], "img");
}

#[test]
fn a_missing_program_is_a_typed_error_not_a_fallback() {
    let error = resolve(&registry(), &pharo(r#"["npx"]"#), |_| None).expect_err("refused");
    assert_eq!(
        error,
        ToolServerError::NotFound {
            plugin: "pharo".into(),
            program: "npx".into()
        }
    );
    assert!(
        error.to_string().starts_with("tool server `pharo`:"),
        "{error}"
    );
}

#[test]
fn an_empty_command_is_refused() {
    let error = resolve(&registry(), &pharo(r#"[" "]"#), found).expect_err("refused");
    assert_eq!(
        error,
        ToolServerError::Declare(ToolsError::EmptyCommand {
            plugin: "pharo".into()
        })
    );
}

pub(super) fn with_installed(files: &[ReviewTabPluginFile]) -> PluginRegistry {
    plugin_registry::build(None, files).0
}

pub(super) const DOCS: &str = r#"{"id":"docs","label":"Docs","kind":"tools","version":"1.0.0","runtime":"process",
    "config":{"name":"docs-server","command":"docs-mcp","args":["--stdio"],"env":{"K":"v"}}}"#;

#[test]
fn an_installed_tools_plugin_is_bound_and_declared_for_every_project() {
    let registry = with_installed(&[installed(".fluid/plugins/docs/plugin.json", DOCS)]);
    assert!(registry.is_bound("docs"));
    let servers = resolve(&registry, &project(""), found).expect("declared");
    assert_eq!(
        servers,
        [McpServerSpec {
            name: "docs-server".into(),
            command: PathBuf::from("/usr/local/bin/docs-mcp"),
            args: vec!["--stdio".into()],
            env: vec![("K".into(), "v".into())],
        }]
    );
}

#[test]
fn an_installed_enabled_for_filter_limits_it_to_those_projects() {
    let text = DOCS.replace(r#""command""#, r#""enabledFor":["pharo"],"command""#);
    let registry = with_installed(&[installed(".fluid/plugins/docs/plugin.json", &text)]);
    assert!(
        resolve(&registry, &project(""), found)
            .expect("ok")
            .is_empty()
    );
    let servers = resolve(&registry, &pharo(r#"["npx"]"#), found).expect("ok");
    assert_eq!(
        servers.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["pharo", "docs-server"]
    );
}

#[test]
fn a_command_less_tools_plugin_is_listed_unbound_with_a_reason_and_never_declared() {
    let text =
        r#"{"id":"bare","label":"Bare","kind":"tools","version":"1.0.0","runtime":"process"}"#;
    let registry = with_installed(&[installed(".fluid/plugins/bare/plugin.json", text)]);
    assert!(!registry.is_bound("bare"));
    let view = registry.view(Vec::new());
    let port = view
        .ports
        .iter()
        .find(|port| port.kind == PluginKind::Tools)
        .expect("tools port");
    let entry = port
        .plugins
        .iter()
        .find(|p| p.manifest.id == "bare")
        .expect("listed");
    assert!(!entry.bound);
    assert!(
        entry
            .unbound_reason
            .as_deref()
            .is_some_and(|r| r.contains("command"))
    );
    assert!(
        resolve(&registry, &project(""), found)
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn a_non_process_tools_plugin_is_refused_and_never_declared() {
    let text = r#"{"id":"wasm-tools","label":"W","kind":"tools","version":"1.0.0","runtime":"wasm",
        "config":{"command":"x"}}"#;
    let (registry, refused) =
        plugin_registry::build(None, &[installed(".fluid/plugins/w/plugin.json", text)]);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(registry.manifest("wasm-tools").is_none());
    assert!(
        resolve(&registry, &project(""), found)
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn a_relative_command_resolves_in_the_plugin_directory() {
    let text = DOCS.replace("docs-mcp", "./serve");
    let files = [installed(".fluid/plugins/docs/plugin.json", &text)];
    let (mut registry, _) = plugin_registry::builtin_registry(None, None);
    registry.load_installed(&files);
    let dir = PathBuf::from("/work/p/.fluid/plugins/docs");
    let manifest = registry.manifest("docs").expect("registered").clone();
    let tools = crate::agents::ConfiguredTools::from_manifest(manifest, Some(&dir)).expect("bound");
    registry
        .bind(
            "docs",
            fluid_core::PortHandle::Tools(std::sync::Arc::new(tools)),
        )
        .expect("bind");
    let servers = resolve(&registry, &project(""), |p| Some(PathBuf::from(p))).expect("declared");
    assert_eq!(
        servers[0].command,
        PathBuf::from("/work/p/.fluid/plugins/docs/./serve")
    );
}
