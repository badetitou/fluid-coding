//! Impact of a change set on the Structure classification (ADR-0063 R3, v0.6).
//!
//! The change set is `git diff <base>` of the analysed root (the review worktree against its base, or
//! the working tree against `HEAD`). Entities of the Model that hold an added line (every entity of a
//! file that only lost lines) are the changed keys; `structure_model::impact` maps each to its placed
//! owner, propagates to the callers and projects onto cells. This module only turns a diff into keys
//! and the result into the wire type.

use std::{collections::HashMap, path::Path, process::Command};

use fluid_core::{DiffLineKind, StructureImpact, StructureImpactedCell, StructureReached};
use structure_model::{Classification, Direction, Model, Propagation, impact};

use crate::model_index::clamp;

/// Reached entities listed; `impactedCells` always covers all of them.
pub const MAX_REACHED: usize = 1_000;
/// Hops an impact follows. Structure reads `None` as unbounded, which on a large repository reaches
/// most of the code; three hops keep the answer about the neighbourhood of the change.
pub const MAX_IMPACT_DEPTH: u32 = 3;

/// `git diff <base>` of `root`: for each changed file (path relative to `root`) the lines added,
/// empty when the file only lost lines.
fn changed_files(root: &Path, base: &str) -> Result<HashMap<String, Vec<u32>>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["diff", base, "--no-color", "--no-ext-diff", "-U0"])
        .output()
        .map_err(|error| format!("git unavailable: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let patch = String::from_utf8_lossy(&output.stdout);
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
            let touched = added.is_empty()
                || entity.range().is_some_and(|range| {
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
    model: &Model,
    root: &Path,
    cls: &Classification,
    base: Option<&str>,
) -> Result<StructureImpact, structure_model::StructureError> {
    let base = base.unwrap_or("HEAD");
    let files = changed_files(root, base).unwrap_or_else(|error| {
        tracing::warn!(root = %root.display(), base, %error, "structure impact: no change set");
        HashMap::new()
    });
    let keys = changed_keys(model, cls, &files);
    let propagation = Propagation {
        direction: Direction::Callers,
        max_depth: Some(MAX_IMPACT_DEPTH),
    };
    let result = impact(model, cls, &keys, &propagation)?;
    Ok(StructureImpact {
        base: base.to_string(),
        changed_files: clamp(files.len()),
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
        reached: result
            .reached
            .into_iter()
            .take(MAX_REACHED)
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
