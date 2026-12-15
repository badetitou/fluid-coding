//! Real-project ingestion for fluid-coding.
//!
//! `fluid-core` stays pure: this crate owns the filesystem, git and JSON reads and turns a configured
//! [`Project`] into the changed files and tasks the server serves. No LLM is involved and nothing is
//! invented: every entry comes from a real file or git output.

mod attachments;
mod changes;

mod branch;
mod branch_delete;
mod git;
mod ledger;
pub use ledger::{
    LedgerError, Loaded as LoadedLedger, ledger_file, load as load_ledger, save as save_ledger,
};
mod finding_anchor;
mod merge;
mod push;
mod verify_audit;
mod verify_worktree;
pub use finding_anchor::resolve_anchor;
pub use verify_audit::{ChangedFile, WorktreeReader};
pub use verify_worktree::{ScratchWorktree, resolve_commit, scratch_root, sweep_scratch};
mod review_state;
mod review_targets;
pub use review_state::{
    Loaded as LoadedReviewState, ReviewStateError, change_set as review_change_set,
    head_commit as review_head_commit, load as load_review_state, save as save_review_state,
    sha256_hex as review_sha256_hex, state_file as review_state_file,
};
mod workspace_git;
mod worktree;
mod worktree_list;

pub use attachments::{
    check_all as check_attachments, describe as describe_attachment, inspect as inspect_attachment,
};
pub use push::DEFAULT_BASE;
pub use workspace_git::{GIT_WORKSPACE_ID, GitWorkspace, git_workspace_manifest};
pub use worktree_list::linked_task_key;
mod error;
mod inspect;
#[cfg(test)]
mod inspect_tests;
mod model_analysis;
mod model_git;
mod model_index;
#[cfg(test)]
mod model_index_tests;
mod model_snapshot;
mod plugin_store;
mod refactor_annotations;
mod refactor_base;
mod refactor_report;
mod refactor_run;
#[cfg(test)]
mod refactor_tests;
mod structure_analysis;
mod structure_change;
#[cfg(test)]
mod structure_graph_tests;
mod structure_impact;
mod structure_rules;
#[cfg(test)]
mod structure_tests;
mod structure_wire;
mod tags_map;
mod tags_map_by_tag;
mod tags_map_changed;
mod tags_map_crates;
mod tags_map_effective;
mod tags_map_graph;
mod tags_map_source;
#[cfg(test)]
mod tags_map_tests;
mod test_path;

pub use structure_analysis::{
    STRUCTURE_PLUGIN_ID, StructureAnalysis, header as structure_header, structure_plugin_manifest,
};
pub use structure_change::ChangeSet;
pub use structure_impact::{MAX_IMPACT_DEPTH, MAX_REACHED};
pub use structure_rules::{LANGUAGE_UNSUPPORTED, RULES_FILE};
pub use structure_wire::{MAX_GRAPH_EDGES, MAX_GRAPH_NODES};
pub use tags_map::{MAX_MAP_NODES, UNTAGGED, answer as tags_map_answer};
pub use tags_map_changed::{ChangeCounts, change_counts as tags_map_changes};
pub use tags_map_graph::{MapGraph, MapNode};
pub use tags_map_source::{CRATE_CONCEPT, CRATE_PREFIX, CrateTagSource, TagSource};
pub use test_path::is_test_path;

pub use model_analysis::{MAX_CYCLE_MEMBERS, MAX_CYCLES, MAX_UNUSED, TOP_DEGREES};
pub use model_index::{ModelError, ModelIndex, ModelOptions, ModelUpdate};
pub use model_snapshot::ModelSnapshotFile;
pub use refactor_annotations::{
    MAX_ANNOTATIONS as MAX_REFACTOR_ANNOTATIONS, SOURCE as REFACTORINGS_SOURCE,
    annotate as annotate_refactorings,
};
pub use refactor_report::{
    RefactorError, Refactorings, SCHEMA as REFACTOR_SCHEMA, detect as detect_refactorings,
};
pub use refactor_run::{RefactorRunError, exact_file_moves, refactoring_annotations};
mod review_tab_plugins;
mod tags_facts;
mod tags_store;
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
pub use tags_facts::{tag_facts, workspace_members};
pub use tags_store::{
    CachedProvider, TagStoreError, read_provider_cache, read_tag_definitions, tags_path,
    write_provider_cache, write_tag_definitions,
};
pub use task_files::{
    TaskWriteError, create_chat_task, create_local_task, next_local_number, update_local_task,
};
pub use tasks::load_local_tasks;

use fluid_core::{Project, Task, WorkspacePort};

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

/// Changed paths in the legacy key-prefixed form (`<repo key>/<path>`); only counts read them. Field names match the demo fixture.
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

/// Build a real workspace snapshot from a validated, local project definition. The changed files
/// come from the `workspace` plugin.
///
/// Recoverable problems (unreadable files, bad tags, missing git, skipped symlinks) are collected in
/// [`WorkspaceData::warnings`]. Only an invalid project or an unusable workspace/repo root fails.
pub fn load(project: &Project, workspace: &dyn WorkspacePort) -> Result<WorkspaceData, IndexError> {
    load_with_base(project, workspace, None)
}

/// Like [`load`], but the changed files also include committed work since `base`. Used to review a
/// task branch checked out in its own worktree.
pub fn load_against(
    project: &Project,
    workspace: &dyn WorkspacePort,
    base: &str,
) -> Result<WorkspaceData, IndexError> {
    load_with_base(project, workspace, Some(base))
}

fn load_with_base(
    project: &Project,
    workspace: &dyn WorkspacePort,
    base: Option<&str>,
) -> Result<WorkspaceData, IndexError> {
    project.validate()?;
    let mut warnings = Vec::new();
    let generation = format!("real:{}", project.id);
    let changed = Changed {
        files: workspace.changed_files(project, base, &mut warnings),
    };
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
