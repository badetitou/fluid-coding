use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

use fluid_core::{PatchProposal, PriceTable};
use serde::ser::Error as _;
use tokio::sync::{Mutex, RwLock};

use crate::{
    RegistryError, demo, error::ApiError, forge::ForgeService, workspace::WorkspaceSnapshot,
};

#[derive(Clone)]
pub(crate) struct AppState {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    /// The one project's indexed facts, replaced as a whole when another project is activated.
    pub(crate) workspace: RwLock<Arc<WorkspaceSnapshot>>,
    pub(crate) patches: RwLock<BTreeMap<String, PatchProposal>>,
    /// Worktree root for patches produced by task runs; absent means the active workspace.
    /// Ids of proposals applied by `apply_patch`, recorded after every file write succeeded.
    pub(crate) applied_patches: RwLock<BTreeSet<String>>,
    pub(crate) patch_roots: RwLock<BTreeMap<String, PathBuf>>,
    pub(crate) projects: RwLock<crate::ProjectRegistry>,
    /// The branch whose checkout the views read instead of the main one; `None` means main.
    pub(crate) review: RwLock<Option<crate::review::ReviewTarget>>,
    /// Additive seam for first-run setup; demo/workspace loading is unchanged.
    pub(crate) setup: crate::setup::SetupContext,
    /// Constructed once; owns forge accounts and their server-side tokens.
    pub(crate) forge: Arc<ForgeService>,
    /// The plugin registry (ADR-0064), built at startup and replaced when the active project or its
    /// installed plugins change. Routes read it; none rebuilds it per request.
    pub(crate) plugins: RwLock<Arc<crate::plugin_registry::PluginSnapshot>>,
    /// Serializes registry rebuilds, so an older one cannot overwrite a newer snapshot.
    pub(crate) plugins_refresh: Mutex<()>,
    /// Machine-level settings path, resolved once so requests never depend on the working directory.
    pub(crate) settings_path: PathBuf,
    /// Serializes the read-modify-write of that file: concurrent patches from fields, dock or page
    /// must not overwrite each other's changes.
    pub(crate) settings_write: Mutex<()>,
    /// Agent sessions recorded from runs since the server started, oldest first.
    pub(crate) sessions: RwLock<Vec<fluid_core::AgentSession>>,
    /// Durable chat transcripts stored under the active project's `.fluid-coding/sessions/`.
    pub(crate) chat_sessions: Mutex<crate::chat_sessions::ChatSessionStore>,
    /// Per-million-token prices for cost estimates (#376), loaded from the repository once.
    pub(crate) prices: Arc<PriceTable>,
    /// OTLP spans stored under the active project's `.fluid-coding/traces/`.
    pub(crate) traces: Mutex<crate::session_traces::SessionTraceStore>,
    /// Opt-in network listener and paired devices (ADR-0049).
    pub(crate) pairing: Arc<crate::pairing::PairingService>,
    /// Bounds finding verifications running at once (ADR-0066); one gate per app, so tests do not share it.
    pub(crate) verify_gate: tokio::sync::Semaphore,
    /// The Model of the checkout the views read (ADR-0063), built in the background.
    pub(crate) model: Arc<crate::model_service::ModelService>,
    /// Structure over that Model: matrix, graph and impact per generation (ADR-0063 R3).
    pub(crate) structure: Arc<crate::structure_service::StructureService>,
    /// The on-demand AI review (#319): its cache, run slot and cancel switch.
    pub(crate) ai_review: Arc<crate::ai_review::AiReviewService>,
    /// `/api/inspect` answers by (generation, key) (ADR-0067).
    pub(crate) inspect: crate::inspect_service::InspectCache,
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
        Self::try_new_with_registry(registry, setup, forge, settings_path)
    }

    pub(crate) fn setup(&self) -> &crate::setup::SetupContext {
        &self.inner.setup
    }

    pub(crate) fn pairing(&self) -> &crate::pairing::PairingService {
        &self.inner.pairing
    }

    pub(crate) fn forge(&self) -> &ForgeService {
        &self.inner.forge
    }

    /// The plugin registry for one request; a rebuild during the request does not change it.
    pub(crate) async fn plugins(&self) -> Arc<crate::plugin_registry::PluginSnapshot> {
        self.inner.plugins.read().await.clone()
    }

    /// The Workspace plugin routes reach the repository through (`registry.workspace()`); a typed
    /// 503 when none is bound.
    pub(crate) async fn repository(&self) -> Result<Arc<dyn fluid_core::WorkspacePort>, ApiError> {
        self.plugins().await.registry.workspace().ok_or_else(|| {
            tracing::error!("no Workspace plugin is bound");
            ApiError::unavailable("no Workspace plugin is bound").with_code("workspace_unbound")
        })
    }

    /// A stable view of the active project's derived facts for one request.
    pub(crate) async fn workspace(&self) -> Arc<WorkspaceSnapshot> {
        self.inner.workspace.read().await.clone()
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
        Self::try_new_with_registry(registry, setup, forge, settings_path)
    }

    fn try_new_with_registry(
        registry: crate::ProjectRegistry,
        setup: crate::setup::SetupContext,
        forge: Arc<ForgeService>,
        settings_path: PathBuf,
    ) -> Result<Self, serde_json::Error> {
        // The configured project is the source of truth. Without one, keep the POC demo so first
        // run, tests and smoke checks still have a workspace to render.
        let configured = registry.is_configured();
        let session_root = registry
            .active()
            .map(|project| PathBuf::from(project.workspace_root))
            .unwrap_or_else(|| PathBuf::from("."));
        let plugin_root = configured
            .then(|| registry.active())
            .flatten()
            .map(|project| crate::plugin_registry::plugin_root(&project));
        let model = Arc::new(crate::model_service::ModelService::default());
        let structure = Arc::new(crate::structure_service::StructureService::default());
        let ai_review = Arc::new(crate::ai_review::AiReviewService::default());
        let plugins = Arc::new(crate::plugin_registry::snapshot_with_model(
            forge.plugins(),
            crate::analysis_plugins::builtin_analyses(&model, &structure, &ai_review),
            crate::plugin_registry::builtin_workspaces(),
            plugin_root.as_deref(),
            Some(&model),
        ));
        let (fields, data_source, base) = if configured {
            let project = registry
                .active()
                .ok_or_else(|| serde_json::Error::custom("no active project"))?;
            let repository = plugins
                .registry
                .workspace()
                .ok_or_else(|| serde_json::Error::custom("no Workspace plugin is bound"))?;
            let base = repository.pull_request_base(&project);
            (
                fluid_index::load(&project, repository.as_ref())
                    .map_err(|error| serde_json::Error::custom(error.to_string()))?
                    .into_demo_fields(),
                "real",
                base,
            )
        } else {
            // The demo has no repo to resolve a default branch from; this is the explicit fallback.
            tracing::info!(
                base = fluid_index::DEFAULT_BASE,
                "demo workspace: default base"
            );
            (
                demo::load()?.into(),
                "demo",
                fluid_index::DEFAULT_BASE.to_string(),
            )
        };
        let workspace = Arc::new(WorkspaceSnapshot::new(fields, data_source, base));
        let prices = Arc::new(match crate::prices::load(&session_root) {
            Ok(table) => table,
            Err(error) => {
                tracing::warn!(%error, "price table: using built-in defaults");
                PriceTable::builtin()
            }
        });
        let inner = Arc::new(Inner {
            workspace: RwLock::new(workspace),
            patches: RwLock::new(BTreeMap::new()),
            applied_patches: RwLock::new(BTreeSet::new()),
            patch_roots: RwLock::new(BTreeMap::new()),
            projects: RwLock::new(registry),
            review: RwLock::new(None),
            setup,
            forge,
            plugins: RwLock::new(plugins),
            plugins_refresh: Mutex::new(()),
            settings_path,
            settings_write: Mutex::new(()),
            sessions: RwLock::new(Vec::new()),
            chat_sessions: Mutex::new(crate::chat_sessions::ChatSessionStore::new(&session_root)),
            prices,
            traces: Mutex::new(crate::session_traces::SessionTraceStore::new(&session_root)),
            pairing: Arc::new(crate::pairing::PairingService::default()),
            verify_gate: tokio::sync::Semaphore::new(crate::routes::MAX_CONCURRENT_VERIFICATIONS),
            model,
            structure,
            ai_review: ai_review.clone(),
            inspect: crate::inspect_service::InspectCache::default(),
        });
        ai_review.attach(Arc::downgrade(&inner));
        Ok(Self { inner })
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
        let workspace = state.workspace().await;
        assert_eq!(workspace.data_source, "real");
        assert_eq!(workspace.generation, "real:real-one");
        assert!(
            workspace
                .tasks
                .read()
                .await
                .values()
                .any(|task| task.title == "First real task")
        );
        fs::remove_dir_all(path).expect("cleanup");
    }

    #[tokio::test]
    async fn no_project_keeps_the_demo_fallback() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fluid-demo-{nanos}-{}", std::process::id()));
        fs::create_dir_all(&path).expect("workspace");
        let state = AppState::try_new_in(path.clone()).expect("demo state");
        let workspace = state.workspace().await;
        assert_eq!(workspace.data_source, "demo");
        assert!(workspace.generation.starts_with("demo@"));
        fs::remove_dir_all(path).expect("cleanup");
    }
}
