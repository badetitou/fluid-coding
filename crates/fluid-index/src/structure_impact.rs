//! Impact of a change set on the Structure classification (ADR-0063 R3).
//!
//! The change set is `git diff <base>` of the analysed root (the review worktree against its base, or
//! the working tree against `HEAD`). A changed entity is a placed top-level entity whose source range
//! holds an added line, or, in a file with only deletions, any placed entity of that file. Propagation
//! is `structure_model::reach` over the same Model: what depends on the change, by relation hops.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    process::Command,
};

use fluid_core::{DiffLineKind, StructureImpact, StructureImpactCell, StructureReached};
use structure_ir::highlight::{Direction, Propagation};
use structure_model::{Classification, Model, Project, reach};

use crate::model_index::clamp;

/// Reached entities listed; the per-cell counts always cover all of them.
pub const MAX_REACHED: usize = 1_000;

/// Lines added in one changed file, or the whole file when nothing was added.
struct ChangedFile {
    added: Vec<u32>,
}

/// `git diff <base>` of `root`: changed files by path relative to `root`.
fn changed_files(root: &Path, base: &str) -> Result<HashMap<String, ChangedFile>, String> {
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
            let path = file.path.trim_start_matches('/').to_string();
            (path, ChangedFile { added })
        })
        .collect())
}

/// Placed top-level entities touched by `files`, sorted by key.
fn changed_entities(
    model: &Model,
    cls: &Classification,
    files: &HashMap<String, ChangedFile>,
) -> Vec<String> {
    let mut keys = Vec::new();
    for key in cls.placements.keys() {
        let Some(entity) = model.by_key(key) else {
            continue;
        };
        let Some(changed) = entity.file().and_then(|file| files.get(file)) else {
            continue;
        };
        let touched = changed.added.is_empty()
            || entity.range().is_some_and(|range| {
                changed
                    .added
                    .iter()
                    .any(|line| (range.start_line + 1..=range.end_line + 1).contains(line))
            });
        if touched {
            keys.push(key.clone());
        }
    }
    keys
}

fn cell_of(cls: &Classification, key: &str) -> Option<String> {
    cls.placements
        .get(key)
        .map(|placement| structure_model::Cell::id_for(&placement.layer, &placement.domain))
}

/// The impact of `base` (or `HEAD`) on the classification. A diff that cannot be read is logged and
/// answers as an empty change set.
pub(crate) fn impact(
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
    let changed = changed_entities(model, cls, &files);
    let reached = if changed.is_empty() {
        BTreeMap::new()
    } else {
        let propagation = Propagation {
            direction: Direction::Callers,
            max_depth: None,
        };
        reach(
            &[Project { prefix: "", model }],
            &[],
            cls,
            &changed,
            &propagation,
        )?
    };

    let mut cells: BTreeMap<String, StructureImpactCell> = BTreeMap::new();
    fn slot(
        cells: &mut BTreeMap<String, StructureImpactCell>,
        cell: String,
    ) -> &mut StructureImpactCell {
        cells
            .entry(cell.clone())
            .or_insert_with(|| StructureImpactCell {
                cell,
                changed: 0,
                reached: 0,
                min_distance: 0,
            })
    }
    for key in &changed {
        if let Some(cell) = cell_of(cls, key) {
            slot(&mut cells, cell).changed += 1;
        }
    }
    let mut listed: Vec<StructureReached> = Vec::new();
    for (key, distance) in &reached {
        let Some(cell) = cell_of(cls, key) else {
            continue;
        };
        let entry = slot(&mut cells, cell.clone());
        entry.min_distance = if entry.reached == 0 {
            *distance
        } else {
            entry.min_distance.min(*distance)
        };
        entry.reached += 1;
        listed.push(StructureReached {
            key: key.clone(),
            name: model
                .by_key(key)
                .map(|entity| entity.name().to_string())
                .unwrap_or_default(),
            cell,
            distance: *distance,
        });
    }
    listed.sort_by(|a, b| a.distance.cmp(&b.distance).then_with(|| a.key.cmp(&b.key)));
    listed.truncate(MAX_REACHED);
    Ok(StructureImpact {
        base: base.to_string(),
        changed_files: clamp(files.len()),
        changed,
        reached: listed,
        cells: cells.into_values().collect(),
    })
}
