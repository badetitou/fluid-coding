//! Builds the kernel's plugin registry (ADR-0064): the built-in plugins and the manifests installed
//! in the active project register through the same `PluginRegistry::register` path.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use fluid_core::{
    ForgeKind, ForgePort, PluginKind, PluginRefusal, PluginRegistry, PluginRuntime, PluginSource,
    PortHandle, Project, ReviewTabPluginFile, forge_manifest, parse_installed_manifest,
};

/// Where a project's installed plugins live: `<workspace root>/.fluid/plugins`. Every caller that
/// builds or refreshes the registry uses this root, as the review tabs do.
pub(crate) fn plugin_root(project: &Project) -> PathBuf {
    PathBuf::from(&project.workspace_root)
}

use crate::{AppState, agents};

/// Built-in plugins. `forge` is the service that backs both forge manifests; `None` lists them
/// unbound (callers that only need manifests). A built-in the registry refuses is a programming
/// error: it is logged and returned as a refusal, never dropped silently.
pub(crate) fn builtin_registry(
    forge: Option<Arc<dyn ForgePort>>,
) -> (PluginRegistry, Vec<PluginRefusal>) {
    let mut registry = PluginRegistry::default();
    let mut refused = Vec::new();
    let mut note = |id: &str, result: Result<(), fluid_core::PluginRegistryError>| {
        if let Err(error) = result {
            tracing::error!(plugin = id, %error, "built-in plugin refused by the registry");
            refused.push(PluginRefusal {
                path: format!("builtin:{id}"),
                code: error.code(),
                message: error.to_string(),
            });
        }
    };
    for agent in agents::builtin_agents() {
        let manifest = agent.manifest();
        let id = manifest.id.clone();
        let result =
            registry.register_bound(manifest, PluginSource::Builtin, PortHandle::Agent(agent));
        note(&id, result);
    }
    for tools in agents::builtin_tools() {
        let manifest = tools.manifest();
        let id = manifest.id.clone();
        let result =
            registry.register_bound(manifest, PluginSource::Builtin, PortHandle::Tools(tools));
        note(&id, result);
    }
    for kind in [ForgeKind::GitHub, ForgeKind::GitLab] {
        let manifest = forge_manifest(kind);
        let id = manifest.id.clone();
        let result = match &forge {
            Some(forge) => registry.register_bound(
                manifest,
                PluginSource::Builtin,
                PortHandle::Forge(forge.clone()),
            ),
            None => registry.register(manifest, PluginSource::Builtin),
        };
        note(&id, result);
    }
    // No Analysis trait exists yet (R4e): Structure is listed, not bound.
    let structure = fluid_index::structure_plugin_manifest();
    let id = structure.id.clone();
    note(&id, registry.register(structure, PluginSource::Builtin));
    (registry, refused)
}

/// Binds every installed agent that declares an ACP command to the same adapter the built-ins use.
/// One without a command stays listed, unbound.
fn bind_installed_agents(registry: &mut PluginRegistry, plugin_dirs: &BTreeMap<String, PathBuf>) {
    let unbound: Vec<_> = registry
        .manifests(PluginKind::Agent)
        .filter(|manifest| {
            manifest.runtime == PluginRuntime::Process && !registry.is_bound(&manifest.id)
        })
        .cloned()
        .collect();
    for manifest in unbound {
        let id = manifest.id.clone();
        let dir = plugin_dirs.get(&id).map(PathBuf::as_path);
        let Some(agent) = agents::ConfiguredAgent::from_manifest(manifest, dir) else {
            tracing::warn!(plugin = %id, "installed agent declares no ACP command; left unbound");
            continue;
        };
        if let Err(error) = registry.bind(&id, PortHandle::Agent(Arc::new(agent))) {
            tracing::error!(plugin = %id, %error, "installed agent could not be bound");
        }
    }
}

/// Binds every installed `process` Tools plugin whose config carries a command. One without a
/// command stays listed, unbound, with the reason.
fn bind_installed_tools(registry: &mut PluginRegistry, plugin_dirs: &BTreeMap<String, PathBuf>) {
    let unbound: Vec<_> = registry
        .manifests(PluginKind::Tools)
        .filter(|manifest| {
            manifest.runtime == PluginRuntime::Process && !registry.is_bound(&manifest.id)
        })
        .cloned()
        .collect();
    for manifest in unbound {
        let id = manifest.id.clone();
        let dir = plugin_dirs.get(&id).map(PathBuf::as_path);
        match agents::ConfiguredTools::from_manifest(manifest, dir) {
            Ok(tools) => {
                if let Err(error) = registry.bind(&id, PortHandle::Tools(Arc::new(tools))) {
                    tracing::error!(plugin = %id, %error, "installed tool server could not be bound");
                }
            }
            Err(reason) => {
                tracing::warn!(plugin = %id, reason, "installed tool server left unbound");
                registry.note_unbound(&id, reason);
            }
        }
    }
}

/// Built-ins first, then the installed manifests, without plugin directories (tests).
#[cfg(test)]
pub(crate) fn build(
    forge: Option<Arc<dyn ForgePort>>,
    installed: &[ReviewTabPluginFile],
) -> (PluginRegistry, Vec<PluginRefusal>) {
    let (registry, refused, _) = build_in(forge, installed, None);
    (registry, refused)
}

/// Like `build`, for a project at `root`: also returns each installed plugin's directory by id, so
/// an agent's relative program resolves there.
fn build_in(
    forge: Option<Arc<dyn ForgePort>>,
    installed: &[ReviewTabPluginFile],
    root: Option<&Path>,
) -> (
    PluginRegistry,
    Vec<PluginRefusal>,
    BTreeMap<String, PathBuf>,
) {
    let (mut registry, mut refused) = builtin_registry(forge);
    refused.extend(registry.load_installed(installed));
    let mut dirs = BTreeMap::new();
    for file in installed {
        let dir = root.and_then(|root| root.join(&file.path).parent().map(Path::to_path_buf));
        if let (Ok(manifest), Some(dir)) = (parse_installed_manifest(file), dir) {
            dirs.insert(manifest.id, dir);
        }
    }
    bind_installed_agents(&mut registry, &dirs);
    bind_installed_tools(&mut registry, &dirs);
    (registry, refused, dirs)
}

/// The registry and what it refused, built once and kept in app state (ADR-0064). It is replaced as
/// a whole when the active project or its installed plugins change.
pub(crate) struct PluginSnapshot {
    pub(crate) registry: PluginRegistry,
    pub(crate) refused: Vec<PluginRefusal>,
    /// The directory of each installed plugin, by id.
    pub(crate) plugin_dirs: BTreeMap<String, PathBuf>,
}

/// The installed manifests of a project, minus the plugins the user switched off (those are not
/// read at all). Unreadable settings are logged and every plugin is read as if enabled.
pub(crate) fn read_installed(root: &Path) -> Vec<ReviewTabPluginFile> {
    let disabled = match fluid_index::read_plugin_settings(root) {
        Ok(settings) => settings.disabled,
        Err(error) => {
            tracing::warn!("plugin settings not applied: {}", error.message);
            Default::default()
        }
    };
    fluid_index::read_review_tab_plugins_except(root, &disabled)
}

/// Builds the registry for a project root (`None` before setup: built-ins only).
pub(crate) fn snapshot(forge: Arc<dyn ForgePort>, root: Option<&Path>) -> PluginSnapshot {
    let files = root.map(read_installed).unwrap_or_default();
    let (registry, refused, plugin_dirs) = build_in(Some(forge), &files, root);
    for refusal in &refused {
        tracing::warn!(path = %refusal.path, code = ?refusal.code, "plugin refused: {}", refusal.message);
    }
    PluginSnapshot {
        registry,
        refused,
        plugin_dirs,
    }
}

/// Rebuilds the registry for `root` and swaps it into app state. Rebuilds are serialized: the lock
/// is held from reading the files to the swap, so a slow earlier rebuild cannot land after a newer
/// one and bring back a stale registry.
pub(crate) async fn refresh(state: &AppState, root: Option<PathBuf>) {
    let _order = state.inner.plugins_refresh.lock().await;
    swap(state, root).await;
}

/// Like `refresh`, for the active project: its root is read once the lock is held, so the rebuild
/// sees the project that is active when it runs.
pub(crate) async fn reload_active(state: &AppState) {
    let _order = state.inner.plugins_refresh.lock().await;
    let root = {
        let projects = state.inner.projects.read().await;
        match projects.active() {
            Some(project) if projects.is_configured() => Some(plugin_root(&project)),
            _ => None,
        }
    };
    swap(state, root).await;
}

async fn swap(state: &AppState, root: Option<PathBuf>) {
    let forge: Arc<dyn ForgePort> = state.inner.forge.clone();
    let built = tokio::task::spawn_blocking(move || snapshot(forge, root.as_deref())).await;
    match built {
        Ok(next) => *state.inner.plugins.write().await = Arc::new(next),
        Err(error) => {
            tracing::error!(%error, "plugin registry rebuild stopped; keeping the old one")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::PluginRefusalCode;

    fn file(path: &str, text: &str) -> ReviewTabPluginFile {
        ReviewTabPluginFile {
            path: path.into(),
            contents: Ok(text.into()),
        }
    }

    #[test]
    fn builtins_register_on_their_ports_with_agents_and_forges_bound() {
        let (registry, refused) = builtin_registry(None);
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
        assert_eq!(registry.ids(PluginKind::Analysis), ["structure"]);
        assert_eq!(registry.ids(PluginKind::Tools), ["pharo"]);
        assert_eq!(registry.tool_servers().len(), 1, "pharo is bound");
        assert!(registry.agent("fake").is_some());
        assert!(registry.forge("forge:github").is_none(), "no service given");
        assert!(!registry.is_bound("structure"));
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
        assert_eq!(registry.ids(PluginKind::Analysis), ["structure", "lint"]);
        assert!(!registry.is_bound("lint"));
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].code, PluginRefusalCode::DuplicateId);
    }
}
