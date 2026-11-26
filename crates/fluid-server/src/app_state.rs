use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use fluid_core::{
    CheckpointStore, CodeGraph, CodeMatrix, Impact, ImpactRequest, MatrixSpec, PatchProposal,
    TagIndex, TaskStore, analyze_impact, build_matrix,
};
use serde::ser::Error as _;
use tokio::sync::{Mutex, RwLock};

use crate::{RegistryError, demo, forge::ForgeService};

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub(crate) graph: CodeGraph,
    pub(crate) spec: MatrixSpec,
    pub(crate) matrix: CodeMatrix,
    pub(crate) impact: Impact,
    /// Model analysis of this generation's graph, computed on the first request and then reused.
    pub(crate) analysis: OnceLock<fluid_index::ModelAnalysis>,
    pub(crate) tags: RwLock<TagIndex>,
    pub(crate) tasks: RwLock<TaskStore>,
    pub(crate) patches: RwLock<BTreeMap<String, PatchProposal>>,
    /// Worktree root for patches produced by task runs; absent means the active workspace.
    /// Ids of proposals applied by `apply_patch`, recorded after every file write succeeded.
    pub(crate) applied_patches: RwLock<BTreeSet<String>>,
    pub(crate) patch_roots: RwLock<BTreeMap<String, PathBuf>>,
    pub(crate) checkpoints: RwLock<CheckpointStore>,
    /// Worktree root for checkpoints created from a task run, so restore targets the same tree.
    pub(crate) checkpoint_roots: RwLock<BTreeMap<String, PathBuf>>,
    pub(crate) projects: RwLock<crate::ProjectRegistry>,
    /// Additive seam for first-run setup; demo/workspace loading is unchanged.
    pub(crate) setup: crate::setup::SetupContext,
    /// Constructed once; owns forge accounts and their server-side tokens.
    pub(crate) forge: Arc<ForgeService>,
    /// Machine-level settings path, resolved once so requests never depend on the working directory.
    pub(crate) settings_path: PathBuf,
    /// Ollama daemon address, resolved once; tests point at a port with no daemon.
    pub(crate) ollama_base_url: String,
    /// `real` when a configured project was indexed, `demo` when no project exists yet.
    pub(crate) data_source: &'static str,
    pub(crate) warnings: Vec<String>,
    pub(crate) generation: String,
    pub(crate) changed_files: Vec<String>,
    pub(crate) changed_symbols: Vec<String>,
    /// Agent sessions recorded from runs since the server started, oldest first.
    pub(crate) sessions: RwLock<Vec<fluid_core::AgentSession>>,
    /// Durable chat transcripts stored under the active project's `.fluid-coding/sessions/`.
    pub(crate) chat_sessions: Mutex<crate::chat_sessions::ChatSessionStore>,
    /// OTLP spans stored under the active project's `.fluid-coding/traces/`.
    pub(crate) traces: Mutex<crate::session_traces::SessionTraceStore>,
}

impl AppState {
    pub(crate) fn try_new() -> Result<Self, serde_json::Error> {
        let workspace = std::env::var_os("FLUID_WORKSPACE")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let registry = crate::ProjectRegistry::from_env(&workspace).map_err(registry_error)?;
        let setup = crate::setup::SetupContext::from_env(&workspace);
        let forge = Arc::new(ForgeService::new(crate::forge::forge_home(&workspace)));
        let settings_path = crate::settings::general_settings_path();
        let ollama_base_url = crate::settings::ollama::base_url_from_env();
        Self::try_new_with_registry(registry, setup, forge, settings_path, ollama_base_url)
    }

    pub(crate) fn setup(&self) -> &crate::setup::SetupContext {
        &self.inner.setup
    }

    pub(crate) fn forge(&self) -> &ForgeService {
        &self.inner.forge
    }

    /// Test entry point: resolves the local index under `<workspace>/.fluid-home`, never the real home.
    #[cfg(test)]
    pub(crate) fn try_new_in(workspace: PathBuf) -> Result<Self, serde_json::Error> {
        let home = workspace.join(".fluid-home");
        let registry =
            crate::ProjectRegistry::in_home(&workspace, home.clone()).map_err(registry_error)?;
        let setup = crate::setup::SetupContext::in_home(home.clone());
        let forge = Arc::new(ForgeService::new(home.join("forge")));
        let settings_path = crate::settings::settings_path_in(&home);
        Self::try_new_with_registry(
            registry,
            setup,
            forge,
            settings_path,
            crate::settings::ollama::TEST_BASE_URL.to_string(),
        )
    }

    fn try_new_with_registry(
        registry: crate::ProjectRegistry,
        setup: crate::setup::SetupContext,
        forge: Arc<ForgeService>,
        settings_path: PathBuf,
        ollama_base_url: String,
    ) -> Result<Self, serde_json::Error> {
        // The configured project is the source of truth. Without one, keep the POC demo so first
        // run, tests and smoke checks still have a workspace to render.
        let configured = registry.is_configured();
        let session_root = registry
            .active()
            .map(|project| PathBuf::from(project.workspace_root))
            .unwrap_or_else(|| PathBuf::from("."));
        let data: fluid_index::DemoFields = if configured {
            let project = registry
                .active()
                .ok_or_else(|| serde_json::Error::custom("no active project"))?;
            fluid_index::load(&project)
                .map_err(|error| serde_json::Error::custom(error.to_string()))?
                .into_demo_fields()
        } else {
            demo::load()?.into()
        };
        let generation = data.generation;
        let matrix = build_matrix(&data.graph, &data.spec, &generation);
        let request = ImpactRequest {
            base: "main".into(),
            head: None,
            changed_files: data.changed.files.clone(),
            changed_symbols: data.changed.symbols.clone(),
            max_depth: 3,
        };
        let impact = analyze_impact(&data.graph, &data.spec, &request);
        let tags = TagIndex::from_tags(data.tags);
        Ok(Self {
            inner: Arc::new(Inner {
                graph: data.graph,
                spec: data.spec,
                matrix,
                impact,
                analysis: OnceLock::new(),
                tags: RwLock::new(tags),
                tasks: RwLock::new(TaskStore::from_tasks(data.tasks)),
                patches: RwLock::new(BTreeMap::new()),
                applied_patches: RwLock::new(BTreeSet::new()),
                patch_roots: RwLock::new(BTreeMap::new()),
                checkpoints: RwLock::new(CheckpointStore::default()),
                checkpoint_roots: RwLock::new(BTreeMap::new()),
                projects: RwLock::new(registry),
                setup,
                forge,
                settings_path,
                ollama_base_url,
                data_source: if configured { "real" } else { "demo" },
                warnings: data.warnings,
                generation,
                changed_files: data.changed.files,
                changed_symbols: data.changed.symbols,
                sessions: RwLock::new(Vec::new()),
                chat_sessions: Mutex::new(crate::chat_sessions::ChatSessionStore::new(
                    &session_root,
                )),
                traces: Mutex::new(crate::session_traces::SessionTraceStore::new(&session_root)),
            }),
        })
    }
}

fn registry_error(error: RegistryError) -> serde_json::Error {
    serde_json::Error::custom(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn workspace() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fluid-real-{nanos}-{}", std::process::id()));
        fs::create_dir_all(path.join("src")).expect("src");
        fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
        fs::create_dir_all(path.join(".claude/issues")).expect("issues");
        fs::write(
            path.join(".fluid-coding/project.json"),
            r#"{"version":1,"id":"real-one","name":"Real one","repos":[{"key":"app","path":"."}]}"#,
        )
        .expect("manifest");
        fs::write(
            path.join("src/Widget.ts"),
            "export class Widget {\n  render(): void {}\n}\n",
        )
        .expect("source");
        fs::write(
            path.join(".claude/issues/1-first.md"),
            "---\nid: 1\ntitle: First real task\nstatus: todo\n---\nBody\n",
        )
        .expect("issue");
        path
    }

    #[tokio::test]
    async fn configured_project_replaces_the_demo_fixtures() {
        let path = workspace();
        let state = AppState::try_new_in(path.clone()).expect("real state");
        assert_eq!(state.inner.data_source, "real");
        assert_eq!(state.inner.generation, "real:real-one");
        assert!(
            state
                .inner
                .graph
                .entities
                .iter()
                .any(|entity| entity.key.contains("Widget"))
        );
        assert!(
            state
                .inner
                .tasks
                .read()
                .await
                .values()
                .any(|task| task.title == "First real task")
        );
        fs::remove_dir_all(path).expect("cleanup");
    }

    #[test]
    fn no_project_keeps_the_demo_fallback() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fluid-demo-{nanos}-{}", std::process::id()));
        fs::create_dir_all(&path).expect("workspace");
        let state = AppState::try_new_in(path.clone()).expect("demo state");
        assert_eq!(state.inner.data_source, "demo");
        assert!(state.inner.generation.starts_with("demo@"));
        fs::remove_dir_all(path).expect("cleanup");
    }
}
