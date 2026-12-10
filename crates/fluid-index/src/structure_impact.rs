//! Impact of a change set on the Structure classification (ADR-0063 R3, v0.6).
//!
//! The change set is `git diff <base>` of the analysed root (the review worktree against its base, or
//! the working tree against `HEAD`). Entities of the Model that hold an added line are the changed
//! keys; a file that only lost lines seeds nothing and is listed in `deletedFiles`; `structure_model::impact` maps each to its placed
//! owner, propagates to the callers and projects onto cells. This module only turns a diff into keys
//! and the result into the wire type.

use std::{collections::HashMap, path::Path};

use fluid_core::{
    DiffLineKind, StructureImpact, StructureImpactedCell, StructureReached, WorkspacePort,
};
use structure_model::{Classification, Direction, Model, Propagation, impact};

use crate::model_index::clamp;

/// Reached entities listed; `reachedTotal` and `impactedCells` always cover all of them.
pub const MAX_REACHED: usize = 1_000;
/// Hops an impact follows. Structure reads `None` as unbounded, which on a large repository reaches
/// most of the code; three hops keep the answer about the neighbourhood of the change.
pub const MAX_IMPACT_DEPTH: u32 = 3;

/// `git diff <base>` of `root`: for each changed file (path relative to `root`) the lines added,
/// empty when the file only lost lines (deleted, or lines removed).
pub(crate) fn changed_files(
    workspace: &dyn WorkspacePort,
    root: &Path,
    base: &str,
) -> Result<HashMap<String, Vec<u32>>, fluid_core::GitError> {
    let patch = workspace.diff_patch(root, base, 0)?;
    Ok(fluid_core::parse_unified_diff(&patch, "")
        .into_iter()
        .map(|file| {
            let added = file
                .lines
                .iter()
                .filter(|line| line.kind == DiffLineKind::Add)
                .filter_map(|line| line.new)
                .collect();
            (file.path.trim_start_matches('/').to_string(), added)
        })
        .collect())
}

/// Keys of the entities the diff touches that sit in, or under, a placed entity.
fn changed_keys(
    model: &Model,
    cls: &Classification,
    files: &HashMap<String, Vec<u32>>,
) -> Vec<String> {
    let placed = |key: &str| cls.placements.contains_key(key);
    let mut keys: Vec<String> = model
        .entities()
        .filter_map(|entity| {
            let added = files.get(entity.file()?)?;
            let touched = entity.range().is_some_and(|range| {
                added
                    .iter()
                    .any(|line| (range.start_line + 1..=range.end_line + 1).contains(line))
            });
            let owned = placed(entity.key()) || entity.ancestors().any(|a| placed(a.key()));
            (touched && owned).then(|| entity.key().to_string())
        })
        .collect();
    keys.sort();
    keys
}

/// The impact of `base` (or `HEAD`) on the classification. A diff that cannot be read is logged and
/// answers as an empty change set.
pub(crate) fn run(
    workspace: &dyn WorkspacePort,
    model: &Model,
    root: &Path,
    cls: &Classification,
    base: Option<&str>,
    max_reached: usize,
) -> Result<StructureImpact, structure_model::StructureError> {
    let base = base.unwrap_or("HEAD");
    let files = changed_files(workspace, root, base).unwrap_or_else(|error| {
        tracing::warn!(root = %root.display(), base, %error, "structure impact: no change set");
        HashMap::new()
    });
    let keys = changed_keys(model, cls, &files);
    let mut deleted_files: Vec<String> = files
        .iter()
        .filter(|(_, added)| added.is_empty())
        .map(|(path, _)| path.clone())
        .collect();
    deleted_files.sort();
    let propagation = Propagation {
        direction: Direction::Callers,
        max_depth: Some(MAX_IMPACT_DEPTH),
    };
    let result = impact(model, cls, &keys, &propagation)?;
    Ok(StructureImpact {
        base: base.to_string(),
        changed_files: clamp(files.len()),
        deleted_files,
        changed_entities: result.changed_entities,
        changed_cells: result.changed_cells,
        impacted_cells: result
            .impacted_cells
            .into_iter()
            .map(|cell| StructureImpactedCell {
                id: cell.id,
                distance: cell.distance,
            })
            .collect(),
        reached_total: clamp(result.reached.len()),
        reached: result
            .reached
            .into_iter()
            .take(max_reached)
            .map(|entity| StructureReached {
                name: model
                    .by_key(&entity.key)
                    .map(|found| found.name().to_string())
                    .unwrap_or_default(),
                key: entity.key,
                cell: entity.cell,
                distance: entity.distance,
            })
            .collect(),
        unplaced_keys: result.unplaced_keys,
    })
}
