//! Small helpers of Change Shape: file ownership, status conversions and sums.

use std::collections::BTreeMap;

use super::{GroupFileState, StatusCounts};
use crate::{ReviewCounts, ReviewStatus, ReviewedEntity};

pub(super) fn status_counts(counts: ReviewCounts) -> StatusCounts {
    StatusCounts {
        viewed: counts.viewed,
        skimmed: counts.skimmed,
        changed: counts.changed,
        unviewed: counts.unviewed,
        total: counts.total,
    }
}

pub(super) fn file_state(status: ReviewStatus) -> GroupFileState {
    match status {
        ReviewStatus::Unviewed => GroupFileState::Unviewed,
        ReviewStatus::Viewed => GroupFileState::Viewed,
        ReviewStatus::Skimmed => GroupFileState::Skimmed,
        ReviewStatus::Changed => GroupFileState::Changed,
    }
}

pub(super) fn len(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

pub(super) fn sum(parts: impl Iterator<Item = StatusCounts>) -> StatusCounts {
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

/// Each file goes to the cell owning most of its changed entities, ties to the first cell id.
/// Returns `(layer, cell) -> [(path, changed entities in the file across all cells)]`, files by path.
pub(super) fn assign_files(
    entities: &[ReviewedEntity],
) -> BTreeMap<(String, String), Vec<(String, u32)>> {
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
