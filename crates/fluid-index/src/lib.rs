//! Real-project ingestion for fluid-coding.
//!
//! `fluid-core` stays pure: this crate owns the filesystem, git and JSON reads and turns a configured
//! [`Project`] into the changed files and tasks the server serves. No LLM is involved and nothing is
//! invented: every entry comes from a real file or git output.

mod attachments;
mod changes;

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
mod model_analysis;
mod model_git;
mod model_index;
#[cfg(test)]
mod model_index_tests;
mod plugin_store;
mod structure_analysis;
mod structure_impact;
mod structure_rules;
#[cfg(test)]
mod structure_tests;
mod structure_wire;

pub use structure_analysis::{
    STRUCTURE_PLUGIN_ID, StructureAnalysis, header as structure_header, structure_plugin_manifest,
};
pub use structure_impact::{MAX_IMPACT_DEPTH, MAX_REACHED};
pub use structure_rules::{LANGUAGE_UNSUPPORTED, RULES_FILE};
pub use structure_wire::{MAX_GRAPH_EDGES, MAX_GRAPH_NODES};

pub use model_analysis::{MAX_CYCLE_MEMBERS, MAX_CYCLES, MAX_UNUSED, TOP_DEGREES};
pub use model_index::{ModelError, ModelIndex, ModelOptions, ModelUpdate};
mod review_tab_plugins;
mod task_files;
mod tasks;

pub use error::IndexError;
pub use plugin_store::{
    install_manifest, installed_plugins, is_installed, read_plugin_settings, settings_path,
    write_plugin_settings,
};
pub use review_tab_plugins::{
    MAX_PLUGIN_MANIFEST_BYTES, plugins_dir, read_review_tab_plugins, read_review_tab_plugins_except,
};
pub use task_files::{
    TaskWriteError, create_chat_task, create_local_task, next_local_number, update_local_task,
};
pub use tasks::load_local_tasks;

use fluid_core::{Project, Task};

/// Everything the server needs to render one configured project. All vectors are sorted so two
/// loads of an unchanged checkout produce identical data.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceData {
    pub changed: Changed,
    pub tasks: Vec<Task>,
    pub warnings: Vec<String>,
    pub generation: String,
}

/// Repo-prefixed changed paths. Field names match the demo fixture.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub files: Vec<String>,
}

/// Structural mirror of `fluid_server::demo::Demo`, with the real generation and warnings added.
/// It exists so integration is one `load(...).map_err(...)?` plus one field-preserving conversion.
#[derive(Debug, Clone)]
pub struct DemoFields {
    pub changed: Changed,
    pub tasks: Vec<Task>,
    pub generation: String,
    pub warnings: Vec<String>,
}

impl From<WorkspaceData> for DemoFields {
    fn from(data: WorkspaceData) -> Self {
        Self {
            changed: data.changed,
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
    let changed = changes::collect(project, base, &mut warnings);
    let tasks = tasks::load(project, &mut warnings);
    warnings.sort();
    warnings.dedup();
    Ok(WorkspaceData {
        changed,
        tasks,
        warnings,
        generation,
    })
}
