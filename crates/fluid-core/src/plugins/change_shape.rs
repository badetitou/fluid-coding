//! Change Shape (ADR-0066 section 1, `groups`): the changed entities partitioned by Structure layer,
//! then cell, with the review progress of each group. Pure: the server hands in the placed entities,
//! the layer order and the review state. The per-status roll-up is `review_rollup` (ADR-0065), not a
//! second copy of it. Connected components are not a grouping here (they fail at scale).

use std::collections::BTreeMap;

use serde::Serialize;

use super::{
    GroupCell, GroupCounts, GroupFile, GroupFileState, GroupLayer, GroupProgress, PluginGroups,
    StatusCounts,
};
use crate::{
    ReviewCounts, ReviewLayerRollup, ReviewState, ReviewStatus, ReviewedEntity, StructureLayer,
    review_rollup,
};

/// Layer and cell of the entities the Structure rules cannot place.
pub const UNPLACED: &str = "unplaced";
/// Caps of the `groups` shape (`PLUGIN_VIEW_LIMITS` in `packages/contracts`).
pub const GROUP_LAYERS: usize = 20;
pub const GROUP_CELLS: usize = 500;
pub const GROUP_FILES: usize = 200;

/// The answer of `change-shape.groups`: the `groups` shape plus the delete-only files, in their own
/// list. Extra keys stay under "Raw data" in the renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeShape {
    #[serde(flatten)]
    pub groups: PluginGroups,
    /// Files the change only trimmed or deleted: they seed no entity and are in no cell.
    pub deleted_files: Vec<String>,
    pub deleted_shown: u32,
    pub deleted_total: u32,
}

fn status_counts(counts: ReviewCounts) -> StatusCounts {
    StatusCounts {
        viewed: counts.viewed,
        skimmed: counts.skimmed,
        changed: counts.changed,
        unviewed: counts.unviewed,
        total: counts.total,
    }
}

fn file_state(status: ReviewStatus) -> GroupFileState {
    match status {
        ReviewStatus::Unviewed => GroupFileState::Unviewed,
        ReviewStatus::Viewed => GroupFileState::Viewed,
        ReviewStatus::Skimmed => GroupFileState::Skimmed,
        ReviewStatus::Changed => GroupFileState::Changed,
    }
}

fn len(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Each file goes to the cell owning most of its changed entities, ties to the first cell id.
/// Returns `(layer, cell) -> [(path, changed entities in the file)]`, files by path.
fn assign_files(entities: &[ReviewedEntity]) -> BTreeMap<(String, String), Vec<(String, u32)>> {
    // path -> cell id -> (layer, cell, entities of the file in that cell)
    type Owners<'a> = BTreeMap<String, (&'a str, &'a str, u32)>;
    let mut per_file: BTreeMap<&str, Owners> = BTreeMap::new();
    for entity in entities {
        let id = format!("{}:{}", entity.layer, entity.cell);
        per_file
            .entry(&entity.path)
            .or_default()
            .entry(id)
            .or_insert((&entity.layer, &entity.cell, 0))
            .2 += 1;
    }
    let mut cells: BTreeMap<(String, String), Vec<(String, u32)>> = BTreeMap::new();
    for (path, owners) in per_file {
        let total = owners.values().map(|owner| owner.2).sum();
        // Owners iterate by cell id: replacing only on a strictly larger count keeps the first on a tie.
        let mut best: Option<(&str, &str, u32)> = None;
        for &owner in owners.values() {
            if best.is_none_or(|held| owner.2 > held.2) {
                best = Some(owner);
            }
        }
        if let Some((layer, cell, _)) = best {
            cells
                .entry((layer.to_string(), cell.to_string()))
                .or_default()
                .push((path.to_string(), total));
        }
    }
    cells
}

fn sum(parts: impl Iterator<Item = StatusCounts>) -> StatusCounts {
    parts.fold(
        StatusCounts {
            viewed: 0,
            skimmed: 0,
            changed: 0,
            unviewed: 0,
            total: 0,
        },
        |a, b| StatusCounts {
            viewed: a.viewed + b.viewed,
            skimmed: a.skimmed + b.skimmed,
            changed: a.changed + b.changed,
            unviewed: a.unviewed + b.unviewed,
            total: a.total + b.total,
        },
    )
}

/// Groups the changed `entities` by layer then cell. `layers` gives Structure's layer order and labels
/// (an unknown layer, such as `unplaced`, goes last). Without `review` there is no `progress` anywhere.
pub fn change_shape(
    entities: &[ReviewedEntity],
    deleted_files: &[String],
    layers: &[StructureLayer],
    review: Option<&ReviewState>,
    scope: &str,
) -> ChangeShape {
    let known: BTreeMap<&str, ReviewStatus> = review
        .map(|review| {
            review
                .files
                .iter()
                .map(|file| (file.path.as_str(), file.status))
                .collect()
        })
        .unwrap_or_default();
    // A changed file the review does not list reads as unviewed, so every entity is counted.
    let statuses: BTreeMap<String, ReviewStatus> = entities
        .iter()
        .map(|entity| {
            let status = known.get(entity.path.as_str()).copied();
            (
                entity.path.clone(),
                status.unwrap_or(ReviewStatus::Unviewed),
            )
        })
        .collect();
    let rollups = review_rollup(entities, &statuses);
    let files = assign_files(entities);

    let mut built: BTreeMap<String, Vec<GroupCell>> = BTreeMap::new();
    for rollup in &rollups.cells {
        let owned = files
            .get(&(rollup.layer.clone(), rollup.cell.clone()))
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut file_counts = ReviewCounts::default();
        let mut listed = Vec::new();
        for (path, entities) in owned {
            let status = statuses
                .get(path)
                .copied()
                .unwrap_or(ReviewStatus::Unviewed);
            file_counts.total += 1;
            match status {
                ReviewStatus::Unviewed => file_counts.unviewed += 1,
                ReviewStatus::Viewed => file_counts.viewed += 1,
                ReviewStatus::Skimmed => file_counts.skimmed += 1,
                ReviewStatus::Changed => file_counts.changed += 1,
            }
            if listed.len() < GROUP_FILES {
                listed.push(GroupFile {
                    path: path.clone(),
                    entities: *entities,
                    state: review.map(|_| file_state(status)),
                });
            }
        }
        built
            .entry(rollup.layer.clone())
            .or_default()
            .push(GroupCell {
                id: format!("{}:{}", rollup.layer, rollup.cell),
                label: rollup.cell.clone(),
                counts: GroupCounts {
                    files: file_counts.total,
                    entities: rollup.counts.total,
                },
                progress: review.map(|_| GroupProgress {
                    files: status_counts(file_counts),
                    entities: status_counts(rollup.counts),
                }),
                files_shown: len(listed.len()),
                files_total: file_counts.total,
                files: listed,
            });
    }
    assemble(
        built,
        &rollups.layers,
        layers,
        review.is_some(),
        deleted_files,
        scope,
    )
}

fn unviewed(cell: &GroupCell) -> u32 {
    cell.progress
        .map_or(cell.counts.entities, |progress| progress.entities.unviewed)
}

fn assemble(
    mut built: BTreeMap<String, Vec<GroupCell>>,
    layer_rollups: &[ReviewLayerRollup],
    layers: &[StructureLayer],
    reviewed: bool,
    deleted_files: &[String],
    scope: &str,
) -> ChangeShape {
    let position = |id: &str| {
        layers
            .iter()
            .find(|layer| layer.id == id)
            .map_or(u32::MAX, |layer| layer.order)
    };
    let mut ids: Vec<String> = built.keys().cloned().collect();
    ids.sort_by_key(|id| (position(id), id.clone()));
    let layers_total = len(ids.len());
    let mut budget = GROUP_CELLS;
    let mut out = Vec::new();
    let mut totals = Vec::new();
    for id in &ids {
        let mut cells = built.remove(id).unwrap_or_default();
        let cells_total = len(cells.len());
        let entity_counts = layer_rollups
            .iter()
            .find(|rollup| &rollup.layer == id)
            .map(|rollup| rollup.counts)
            .unwrap_or_default();
        let counts = GroupCounts {
            files: cells.iter().map(|cell| cell.counts.files).sum(),
            entities: entity_counts.total,
        };
        let progress = reviewed.then(|| GroupProgress {
            files: sum(cells
                .iter()
                .filter_map(|cell| cell.progress)
                .map(|progress| progress.files)),
            entities: status_counts(entity_counts),
        });
        totals.push((counts, progress));
        if out.len() >= GROUP_LAYERS || budget == 0 {
            continue;
        }
        // Most unfinished first, then by id; the cut keeps the cells still to review.
        cells.sort_by(|a, b| unviewed(b).cmp(&unviewed(a)).then_with(|| a.id.cmp(&b.id)));
        cells.truncate(budget);
        budget -= cells.len();
        out.push(GroupLayer {
            label: layers
                .iter()
                .find(|layer| &layer.id == id)
                .map_or_else(|| id.clone(), |layer| layer.label.clone()),
            id: id.clone(),
            counts,
            progress,
            cells_shown: len(cells.len()),
            cells_total,
            cells,
        });
    }
    let counts = GroupCounts {
        files: totals.iter().map(|(counts, _)| counts.files).sum(),
        entities: totals.iter().map(|(counts, _)| counts.entities).sum(),
    };
    let progress = reviewed.then(|| GroupProgress {
        files: sum(totals
            .iter()
            .filter_map(|(_, progress)| *progress)
            .map(|progress| progress.files)),
        entities: sum(totals
            .iter()
            .filter_map(|(_, progress)| *progress)
            .map(|progress| progress.entities)),
    });
    let mut deleted = deleted_files.to_vec();
    deleted.sort();
    let deleted_total = len(deleted.len());
    deleted.truncate(GROUP_FILES);
    ChangeShape {
        groups: PluginGroups {
            view: "groups".into(),
            by: vec!["layer".into(), "cell".into()],
            scope: scope.into(),
            counts,
            progress,
            layers: out,
            layers_total,
        },
        deleted_shown: len(deleted.len()),
        deleted_total,
        deleted_files: deleted,
    }
}
