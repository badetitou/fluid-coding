//! Real-project ingestion for fluid-coding.
//!
//! `fluid-core` stays pure: this crate owns the filesystem, git and JSON reads and turns a configured
//! [`Project`] into the same graph, matrix spec, changes, tags and tasks the server already serves.
//! No LLM is involved and nothing is invented: every entity comes from a real file and a built-in
//! language provider.
//!
//! # Server integration
//!
//! `WorkspaceData` has the exact field names of `fluid_server::demo::Demo`, plus `warnings` and
//! `generation`. [`DemoFields`] mirrors that struct (including `changed.files`/`changed.symbols`) so
//! `AppState::try_new_with_registry` only needs to replace the fixture load:
//!
//! ```text
//! let project = registry.active().ok_or_else(|| /* typed registry error */)?;
//! let data = fluid_index::load(&project).map_err(serde::ser::Error::custom)?;
//! let demo = data.into_demo_fields(); // graph, spec, changed, tags, tasks, generation, warnings
//! ```
//!
//! `build_matrix(&demo.graph, &demo.spec, &demo.generation)`, the `ImpactRequest` made from
//! `demo.changed.files`/`demo.changed.symbols`, `TagIndex::from_tags(demo.tags)` and
//! `TaskStore::from_tasks(demo.tasks)` then keep working unchanged.

mod attachments;
mod changes;

mod baseline;
mod branch;
mod branch_delete;
mod merge;
mod push;
mod review_targets;
mod worktree;
mod worktree_list;

pub use attachments::{
    check_all as check_attachments, describe as describe_attachment, inspect as inspect_attachment,
};
pub use baseline::{BaselineAnalysis, analyze_at as analyze_baseline};
pub use branch::{BranchStart, BranchStartError, start_branch};
pub use branch_delete::{
    BranchDeleteError, BranchDeleted, DeletePreview, delete_branch, preview_branch_delete,
};
pub use changes::{CurrentBranch, collect_diffs, current_branch, origin_url};
pub use merge::{MergeError, merge_branch};
pub use push::{PushError, pull_request_base, push_branch};
pub use review_targets::{list_local_branches, review_worktree};
pub use worktree::{TaskWorktree, WorktreeStartError, existing_task_worktree, start_task_worktree};
pub use worktree_list::{WorktreeEntry, WorktreeListError, linked_task_key, list_worktrees};
mod error;
mod files;
mod graph;
mod matrix_file;
mod matrix_spec;
mod model_bridge;
mod model_rows;
mod plugin_store;
mod review_tab_plugins;
mod structure_bridge;
mod structure_matrix;
mod structure_process;
mod tags;
mod task_files;
mod tasks;
mod teams_file;

pub use error::IndexError;
pub use model_bridge::{
    DEFAULT_MAX_DEPTH, ImpactRow, ModelAnalysis, analyze, analyze_with_depth, analyze_with_seeds,
    to_model,
};
pub use model_rows::{DegreeRow, MAX_DEGREE_ROWS, MAX_UNUSED_ROWS, UnusedRow};
pub use plugin_store::{
    install_manifest, installed_plugins, is_installed, read_plugin_settings, settings_path,
    write_plugin_settings,
};
pub use review_tab_plugins::{
    MAX_PLUGIN_MANIFEST_BYTES, plugins_dir, read_review_tab_plugins, read_review_tab_plugins_except,
};
pub use structure_bridge::{
    MINIMUM_STRUCTURE_VERSION, STRUCTURE_ANALYZE_TIMEOUT, STRUCTURE_INSTALL_COMMAND,
    StructureBridge, StructureBridgeError, StructureVersion, analyze_worktree,
};
pub use structure_matrix::{
    StructureCell, StructureDomainNode, StructureEdgeGroup, StructureLayer, StructureMatrix,
    StructureProject, StructureStats,
};
pub use task_files::{
    TaskWriteError, create_chat_task, create_local_task, next_local_number, update_local_task,
};
pub use tasks::load_local_tasks;
pub use teams_file::{TeamsFileError, load_teams, save_teams, teams_path};

use fluid_core::{CodeGraph, MatrixSpec, Project, TagAssignment, Task, builtin_language_plugins};

/// Everything the server needs to render one configured project. All vectors are sorted so two
/// loads of an unchanged checkout produce identical data.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceData {
    pub graph: CodeGraph,
    pub spec: MatrixSpec,
    pub changed: Changed,
    pub tags: Vec<TagAssignment>,
    pub tasks: Vec<Task>,
    pub warnings: Vec<String>,
    pub generation: String,
}

/// Repo-prefixed changed paths and their real entity keys. Field names match the demo fixture.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub files: Vec<String>,
    pub symbols: Vec<String>,
}

/// Structural mirror of `fluid_server::demo::Demo`, with the real generation and warnings added.
/// It exists so integration is one `load(...).map_err(...)?` plus one field-preserving conversion.
#[derive(Debug, Clone)]
pub struct DemoFields {
    pub graph: CodeGraph,
    pub spec: MatrixSpec,
    pub changed: Changed,
    pub tags: Vec<TagAssignment>,
    pub tasks: Vec<Task>,
    pub generation: String,
    pub warnings: Vec<String>,
}

impl From<WorkspaceData> for DemoFields {
    fn from(data: WorkspaceData) -> Self {
        Self {
            graph: data.graph,
            spec: data.spec,
            changed: data.changed,
            tags: data.tags,
            tasks: data.tasks,
            generation: data.generation,
            warnings: data.warnings,
        }
    }
}

impl WorkspaceData {
    /// Convert to the server's existing field names without copying or renaming any data.
    pub fn into_demo_fields(self) -> DemoFields {
        self.into()
    }
}

/// Build a real workspace snapshot from a validated, local project definition.
///
/// Recoverable problems (unreadable files, bad tags, missing git, skipped symlinks) are collected in
/// [`WorkspaceData::warnings`]. Only an invalid project or an unusable workspace/repo root fails.
pub fn load(project: &Project) -> Result<WorkspaceData, IndexError> {
    load_with_base(project, None)
}

/// Like [`load`], but the changed files also include committed work since `base`. Used to review a
/// task branch checked out in its own worktree.
pub fn load_against(project: &Project, base: &str) -> Result<WorkspaceData, IndexError> {
    load_with_base(project, Some(base))
}

fn load_with_base(project: &Project, base: Option<&str>) -> Result<WorkspaceData, IndexError> {
    project.validate()?;
    let mut warnings = Vec::new();
    let generation = format!("real:{}", project.id);
    let plugins = builtin_language_plugins();
    let files = files::collect(project, &mut warnings)?;
    let graph = graph::build(project, &files, &plugins, &mut warnings);
    let rules = matrix_file::load(project, &mut warnings);
    let spec = matrix_spec::build(&graph, &rules);
    let changed = changes::collect(project, &graph, base, &mut warnings);
    let tags = tags::load(project, &mut warnings);
    let tasks = tasks::load(project, &mut warnings);
    warnings.sort();
    warnings.dedup();
    Ok(WorkspaceData {
        graph,
        spec,
        changed,
        tags,
        tasks,
        warnings,
        generation,
    })
}
