//! Blast Radius (#294, ADR-0066): one chip per changed entity saying how many entities reach it within
//! `MAX_IMPACT_DEPTH` hops, how many of those sit in review files not yet viewed, and that the count is
//! approximate (call edges are name-matched: cross-file only when the name is unique, same-file ignoring
//! the receiver). The words are in `blast_radius_text`.
//!
//! The per-entity walk goes backward over `calls` and `references`, bounded by depth and by
//! `MAX_PER_ENTITY` visited entities, so a hot function costs a bounded amount. Changed entities are
//! excluded from the walk, as Structure's impact excludes them: a caller that is itself part of the
//! change is reviewed on its own chip, and the scope line says so. The answer is also bounded in bytes.

use std::collections::{HashMap, HashSet};

use fluid_core::{
    ReviewState, ReviewStatus, StructureImpact,
    plugins::{Annotation, AnnotationKind, AnnotationSide, Confidence, PluginAnnotations},
};
use model_factory::{
    EntityRef,
    core::{EntityId, Model, Provenance, RelationKind},
};

use crate::{
    blast_radius_text::{Cuts, Reach, detail, label, scope},
    structure_impact::MAX_IMPACT_DEPTH,
};

/// Id of the producer, shown on hover.
pub const BLAST_RADIUS_SOURCE: &str = "blast-radius";
/// Entities visited per changed entity; a walk that stops here is labelled "N+".
pub const MAX_PER_ENTITY: usize = 200;
/// Chips listed (under the 5,000 `annotations` limit of ADR-0066); `total` always counts all of them.
pub const MAX_CHIPS: usize = 2_000;
/// Chips per file (`annotationsPerFile`).
pub const MAX_CHIPS_PER_FILE: usize = 200;
/// Bytes of the chips listed; the answer stays well under 1 MiB whatever the names look like.
pub const MAX_CHIP_BYTES: usize = 900 * 1024;
/// Impacted cells above which the detail names layers, not cells.
pub const AGGREGATE_CELLS: usize = 100;

type Status<'a> = HashMap<&'a str, ReviewStatus>;

fn followed(kind: &RelationKind) -> bool {
    matches!(kind, RelationKind::Calls | RelationKind::References)
}

/// Entities that reach `start` backward over calls and references, nearest first. With a review, a
/// reaching entity counts as unviewed when its file is in the review and unviewed or changed since
/// viewed, and as outside the review when its file is not in it.
fn reach<'a>(
    start: EntityRef<'a>,
    changed: &HashSet<EntityId>,
    cells: &HashMap<&str, &'a str>,
    status: Option<&Status<'_>>,
) -> Reach<'a> {
    let mut seen: HashSet<EntityId> = HashSet::from([start.id()]);
    let mut frontier: Vec<(EntityRef<'a>, bool)> = vec![(start, false)];
    let mut out = Reach {
        names: Vec::new(),
        cells: Vec::new(),
        unviewed: 0,
        outside: 0,
        total: 0,
        cut: false,
        weak: 0,
    };
    'depth: for _ in 0..MAX_IMPACT_DEPTH {
        let mut next = Vec::new();
        for (entity, approximate) in &frontier {
            for relation in entity.incoming().filter(|r| followed(r.kind())) {
                let from = relation.from();
                if from.external() || changed.contains(&from.id()) || !seen.insert(from.id()) {
                    continue;
                }
                if out.names.len() >= MAX_PER_ENTITY {
                    out.cut = true;
                    break 'depth;
                }
                let weak = *approximate || relation.provenance() == Provenance::TreeSitter;
                out.weak += u32::from(weak);
                out.total += 1;
                out.names.push(from.name());
                if let Some(cell) = cells.get(from.key()) {
                    out.cells.push(cell);
                }
                if let Some(status) = status {
                    match from.file().and_then(|path| status.get(path)) {
                        None => out.outside += 1,
                        Some(ReviewStatus::Unviewed | ReviewStatus::Changed) => out.unviewed += 1,
                        Some(ReviewStatus::Viewed | ReviewStatus::Skimmed) => {}
                    }
                }
                next.push((from, weak));
            }
        }
        frontier = next;
    }
    out
}

fn bytes(chip: &Annotation) -> usize {
    200 + chip.id.len()
        + chip.path.len()
        + chip.label.len()
        + chip.detail.as_ref().map_or(0, String::len)
}

/// One chip per changed entity of `impact`, over `model`, joined with the review marks when present.
/// Containers whose own members are changed carry no chip: their members do.
pub fn blast_radius(
    model: &Model,
    impact: &StructureImpact,
    review: Option<&ReviewState>,
) -> PluginAnnotations {
    let status: Option<Status<'_>> = review.map(|review| {
        review
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.status))
            .collect()
    });
    let cells: HashMap<&str, &str> = impact
        .reached
        .iter()
        .map(|r| (r.key.as_str(), r.cell.as_str()))
        .collect();
    let entities: Vec<EntityRef<'_>> = impact
        .changed_entities
        .iter()
        .filter_map(|key| model.by_key(key))
        .collect();
    let changed: HashSet<EntityId> = entities.iter().map(|e| e.id()).collect();
    let containers: HashSet<EntityId> = entities
        .iter()
        .flat_map(|e| e.ancestors().map(|a| a.id()))
        .collect();
    let aggregate = impact.impacted_cells.len() > AGGREGATE_CELLS;
    let mut chips: Vec<(u32, u32, Annotation)> = Vec::new();
    for entity in &entities {
        let (Some(path), Some(range)) = (entity.file(), entity.range()) else {
            continue;
        };
        if containers.contains(&entity.id()) {
            continue;
        }
        let found = reach(*entity, &changed, &cells, status.as_ref());
        let confidence = if found.cut || found.weak == found.total {
            Confidence::Low
        } else {
            Confidence::Likely
        };
        let line = range.start_line + 1;
        chips.push((
            found.unviewed,
            found.total,
            Annotation {
                id: format!("radius:{path}:{line}:{}", entity.key()),
                path: path.to_string(),
                side: AnnotationSide::New,
                line,
                end_line: None,
                kind: AnnotationKind::Chip,
                label: label(&found, status.is_some()),
                detail: Some(detail(&found, aggregate, impact)),
                fold_reason: None,
                confidence,
                approximate: true,
                source: BLAST_RADIUS_SOURCE.into(),
            },
        ));
    }
    // Most unviewed first, then widest reach: the cut keeps the chips that matter most.
    chips.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then_with(|| (&a.2.path, a.2.line, &a.2.id).cmp(&(&b.2.path, b.2.line, &b.2.id)))
    });
    let total = u32::try_from(chips.len()).unwrap_or(u32::MAX);
    let mut per_file: HashMap<String, usize> = HashMap::new();
    let mut used = 0usize;
    let annotations: Vec<Annotation> = chips
        .into_iter()
        .map(|(_, _, chip)| chip)
        .filter(|chip| {
            let n = per_file.entry(chip.path.clone()).or_default();
            *n += 1;
            *n <= MAX_CHIPS_PER_FILE
        })
        .take(MAX_CHIPS)
        .take_while(|chip| {
            used += bytes(chip);
            used <= MAX_CHIP_BYTES
        })
        .collect();
    let shown = u32::try_from(annotations.len()).unwrap_or(u32::MAX);
    PluginAnnotations {
        view: "annotations".into(),
        scope: scope(impact, aggregate, &Cuts { shown, total }, MAX_PER_ENTITY),
        shown,
        total,
        annotations,
    }
}
