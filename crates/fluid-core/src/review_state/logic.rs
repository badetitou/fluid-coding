use std::collections::BTreeMap;

use super::types::*;

/// Current hash of every changed file (`None` for a file the change deleted), keyed by path.
pub type CurrentHashes = BTreeMap<String, Option<String>>;

/// A changed entity: it inherits the status of its file (ADR-0065 roll-ups).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewedEntity {
    pub layer: String,
    pub cell: String,
    pub path: String,
}

/// A refused batch: the path of a `mark` that is not in the change set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathNotInChange(pub String);

/// Status of a changed file. A mark whose hash differs from the current one (edited, deleted or
/// restored) reads as `Changed`; the stored mark is never touched here.
pub fn mark_status(mark: Option<&StoredMark>, current_hash: Option<&str>) -> ReviewStatus {
    match mark {
        None => ReviewStatus::Unviewed,
        Some(mark) if mark.hash.as_deref() != current_hash => ReviewStatus::Changed,
        Some(mark) => match mark.kind {
            MarkKind::Viewed => ReviewStatus::Viewed,
            MarkKind::Skimmed => ReviewStatus::Skimmed,
        },
    }
}

/// Applies a batch atomically: every `mark` is checked first, so a refused batch changes nothing.
/// `revision` rises by one per non-empty batch. The client sent no hash or time: they come from
/// `current`, `now` and `head`.
pub fn apply_review_ops(
    state: &mut StoredState,
    ops: &[ReviewStateOp],
    current: &CurrentHashes,
    now: &str,
    head: Option<&str>,
) -> Result<(), PathNotInChange> {
    for op in ops {
        if let ReviewStateOp::Mark { path, .. } = op
            && !current.contains_key(path)
        {
            return Err(PathNotInChange(path.clone()));
        }
    }
    for op in ops {
        match op {
            ReviewStateOp::Mark { path, kind } => {
                let hash = current.get(path).cloned().flatten();
                state.marks.insert(
                    path.clone(),
                    StoredMark {
                        kind: *kind,
                        hash,
                        at: now.to_string(),
                        head_at_mark: head.map(str::to_string),
                    },
                );
            }
            ReviewStateOp::Clear { path } => {
                state.marks.remove(path);
            }
        }
    }
    if !ops.is_empty() {
        state.revision += 1;
    }
    Ok(())
}

/// Statuses of the changed files, by path.
pub fn review_file_statuses(
    state: &StoredState,
    current: &CurrentHashes,
) -> BTreeMap<String, ReviewStatus> {
    current
        .iter()
        .map(|(path, hash)| {
            (
                path.clone(),
                mark_status(state.marks.get(path), hash.as_deref()),
            )
        })
        .collect()
}

/// The response body: statuses derived now, orphans listed, roll-ups when `entities` is known.
pub fn build_review_response(
    state: &StoredState,
    recovered: bool,
    current: &CurrentHashes,
    entities: Option<&[ReviewedEntity]>,
) -> ReviewStateResponse {
    let statuses = review_file_statuses(state, current);
    let mut totals = ReviewTotals::default();
    let files = current
        .iter()
        .map(|(path, hash)| {
            let mark = state.marks.get(path);
            let status = mark_status(mark, hash.as_deref());
            totals.files += 1;
            match status {
                ReviewStatus::Unviewed => totals.unviewed += 1,
                ReviewStatus::Viewed => totals.viewed += 1,
                ReviewStatus::Skimmed => totals.skimmed += 1,
                ReviewStatus::Changed => totals.changed += 1,
            }
            ReviewFile {
                path: path.clone(),
                status,
                kind: mark.map(|mark| mark.kind),
                hash: hash.clone(),
                marked_at: mark.map(|mark| mark.at.clone()),
                head_at_mark: mark.and_then(|mark| mark.head_at_mark.clone()),
                moved_from: None,
            }
        })
        .collect();
    let orphans = state
        .marks
        .iter()
        .filter(|(path, _)| !current.contains_key(*path))
        .map(|(path, mark)| ReviewOrphan {
            path: path.clone(),
            kind: mark.kind,
            marked_at: mark.at.clone(),
        })
        .collect();
    ReviewStateResponse {
        version: REVIEW_STATE_VERSION,
        key: state.key.clone(),
        revision: state.revision,
        recovered,
        totals,
        files,
        orphans,
        rollups: entities.map(|entities| review_rollup(entities, &statuses)),
    }
}

/// A file `exact`ly moved by the change: Model's `move-file` step, confidence `exact`, not approximate
/// (ADR-0086). The only evidence a mark may follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMove {
    pub from: String,
    pub to: String,
}

/// Like [`build_review_response`], with marks that follow `exact` file moves (ADR-0065 amendment).
///
/// A mark on `from` is read as the mark of `to` when `from` is gone (left the change set or deleted), `to` is in it without a
/// mark of its own, and the mark's hash equals `to`'s current hash (moved, not edited). Nothing is
/// stored: the mark stays on `from` until the next `PUT` for `to`; a lower-confidence step, an edited
/// file or no detection leaves it an orphan, as before.
pub fn build_review_response_following(
    state: &StoredState,
    recovered: bool,
    current: &CurrentHashes,
    entities: Option<&[ReviewedEntity]>,
    moves: &[FileMove],
) -> ReviewStateResponse {
    let mut view = state.clone();
    let mut moved_from = BTreeMap::new();
    for FileMove { from, to } in moves {
        let Some(mark) = state.marks.get(from) else {
            continue;
        };
        // `from` is gone: out of the change set, or deleted by it (`None` hash, what a move looks like).
        let carried = current.get(from).is_none_or(Option::is_none)
            && !state.marks.contains_key(to)
            && !view.marks.contains_key(to)
            && mark.hash.is_some()
            && current.get(to).is_some_and(|hash| *hash == mark.hash);
        if carried {
            view.marks.remove(from);
            view.marks.insert(to.clone(), mark.clone());
            moved_from.insert(to.clone(), from.clone());
        }
    }
    let mut response = build_review_response(&view, recovered, current, entities);
    for file in &mut response.files {
        file.moved_from = moved_from.remove(&file.path);
    }
    response
}

fn count(counts: &mut ReviewCounts, status: ReviewStatus) {
    counts.total += 1;
    match status {
        ReviewStatus::Unviewed => counts.unviewed += 1,
        ReviewStatus::Viewed => counts.viewed += 1,
        ReviewStatus::Skimmed => counts.skimmed += 1,
        ReviewStatus::Changed => counts.changed += 1,
    }
}

/// Counts of changed entities by status, per `(layer, cell)` and per layer (the sum of its cells).
/// An entity whose file is not in the change set is not counted. Sorted by layer, then cell.
pub fn review_rollup(
    entities: &[ReviewedEntity],
    statuses: &BTreeMap<String, ReviewStatus>,
) -> ReviewRollups {
    let mut cells: BTreeMap<(&str, &str), ReviewCounts> = BTreeMap::new();
    let mut layers: BTreeMap<&str, ReviewCounts> = BTreeMap::new();
    for entity in entities {
        let Some(&status) = statuses.get(&entity.path) else {
            continue;
        };
        count(
            cells.entry((&entity.layer, &entity.cell)).or_default(),
            status,
        );
        count(layers.entry(&entity.layer).or_default(), status);
    }
    ReviewRollups {
        layers: layers
            .into_iter()
            .map(|(layer, counts)| ReviewLayerRollup {
                layer: layer.to_string(),
                counts,
            })
            .collect(),
        cells: cells
            .into_iter()
            .map(|((layer, cell), counts)| ReviewCellRollup {
                layer: layer.to_string(),
                cell: cell.to_string(),
                counts,
            })
            .collect(),
    }
}
