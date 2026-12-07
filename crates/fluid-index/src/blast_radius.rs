//! Blast Radius (#294, ADR-0066): one chip per changed entity saying how many entities reach it within
//! `MAX_IMPACT_DEPTH` hops, how many of those sit in files the reviewer has not viewed, and that the
//! count is approximate. Wording is binding: "reached" (the relation kind is not known), "none found"
//! (never "no callers" or "safe"), and every chip is `approximate: true` because call edges are
//! name-matched (cross-file only when the name is unique, same-file ignoring the receiver).
//!
//! The per-entity walk goes backward over `calls` and `references`, bounded by depth and by
//! `MAX_PER_ENTITY` visited entities, so a hot function costs a bounded amount. The scope line carries
//! the true total of the whole change's impact ("N of M reached") when Structure cut its list.

use std::collections::{BTreeMap, HashMap, HashSet};

use fluid_core::{
    ReviewState, ReviewStatus, StructureImpact,
    plugins::{Annotation, AnnotationKind, AnnotationSide, Confidence, PluginAnnotations},
};
use model_factory::{
    EntityRef,
    core::{EntityId, Model, Provenance, RelationKind},
};

use crate::structure_impact::MAX_IMPACT_DEPTH;

/// Id of the producer, shown on hover.
pub const BLAST_RADIUS_SOURCE: &str = "blast-radius";
/// Entities visited per changed entity; a walk that stops here is labelled "N+".
pub const MAX_PER_ENTITY: usize = 200;
/// Chips listed (`annotations` limit of ADR-0066); `total` always counts all of them.
pub const MAX_CHIPS: usize = 5_000;
/// Chips per file (`annotationsPerFile`).
pub const MAX_CHIPS_PER_FILE: usize = 200;
/// Impacted cells above which the detail names layers, not cells.
pub const AGGREGATE_CELLS: usize = 100;
const NAMES_SHOWN: usize = 3;

struct Reach<'a> {
    names: Vec<&'a str>,
    cells: Vec<&'a str>,
    unviewed: u32,
    total: u32,
    cut: bool,
    weak: u32,
}

type Status<'a> = HashMap<&'a str, ReviewStatus>;

fn followed(kind: &RelationKind) -> bool {
    matches!(kind, RelationKind::Calls | RelationKind::References)
}

/// Whether the reviewer still has to see a file: unviewed, changed since viewed, or not in the review.
fn unseen(status: &Status<'_>, path: Option<&str>) -> bool {
    path.is_none_or(|path| {
        matches!(
            status.get(path),
            None | Some(ReviewStatus::Unviewed | ReviewStatus::Changed)
        )
    })
}

/// Entities that reach `start` backward over calls and references, nearest first.
fn reach<'a>(
    start: EntityRef<'a>,
    changed: &HashSet<EntityId>,
    cells: &HashMap<&str, &'a str>,
    status: Option<&Status<'_>>,
) -> Reach<'a> {
    let mut seen: HashSet<EntityId> = HashSet::from([start.id()]);
    let mut frontier: Vec<(EntityRef<'_>, bool)> = vec![(start, false)];
    let mut out = Reach {
        names: Vec::new(),
        cells: Vec::new(),
        unviewed: 0,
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
                if status.is_some_and(|status| unseen(status, from.file())) {
                    out.unviewed += 1;
                }
                next.push((from, weak));
            }
        }
        frontier = next;
    }
    out
}

fn label(reach: &Reach<'_>, reviewed: bool) -> String {
    if reach.total == 0 {
        return "none found (approximate)".into();
    }
    let unviewed = if reviewed {
        format!(", {} unviewed", reach.unviewed)
    } else {
        String::new()
    };
    let plus = if reach.cut { "+" } else { "" };
    format!("{}{plus} reached{unviewed} (approximate)", reach.total)
}

fn layer_of(cell: &str) -> &str {
    cell.split(':').next().unwrap_or(cell)
}

fn tally<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_default() += 1;
    }
    let mut sorted: Vec<_> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    sorted
        .iter()
        .take(NAMES_SHOWN)
        .map(|(name, n)| format!("{name} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn detail(reach: &Reach<'_>, aggregate: bool) -> String {
    if reach.total == 0 {
        return format!(
            "nothing found reaching it within {MAX_IMPACT_DEPTH} hops; the edges are approximate, so this is unknown, not safe"
        );
    }
    let mut names = reach.names.clone();
    names.sort_unstable();
    let more = names.len().saturating_sub(NAMES_SHOWN);
    let listed = names
        .iter()
        .take(NAMES_SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    let tail = if more > 0 {
        format!(" +{more}")
    } else {
        String::new()
    };
    let by = if reach.cells.is_empty() {
        String::new()
    } else if aggregate {
        format!(
            "; by layer: {}",
            tally(reach.cells.iter().map(|c| layer_of(c)))
        )
    } else {
        format!("; in cells: {}", tally(reach.cells.iter().copied()))
    };
    format!("{listed}{tail}{by}")
}

/// The scope line: depth, the approximate caveat, and "N of M reached" when Structure cut its list.
fn scope(impact: &StructureImpact, aggregate: bool) -> String {
    let mut line =
        format!("reached within {MAX_IMPACT_DEPTH} hops, approximate (name-matched edges)");
    let listed = u32::try_from(impact.reached.len()).unwrap_or(u32::MAX);
    if impact.reached_total > listed {
        line.push_str(&format!(
            "; {listed} of {} reached listed for the whole change",
            impact.reached_total
        ));
    } else {
        line.push_str(&format!(
            "; {} reached across the whole change",
            impact.reached_total
        ));
    }
    if aggregate {
        let by = tally(impact.reached.iter().map(|r| layer_of(&r.cell)));
        line.push_str(&format!(
            "; {} impacted cells, shown by layer ({by})",
            impact.impacted_cells.len()
        ));
    }
    line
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
                detail: Some(detail(&found, aggregate)),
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
    let annotations: Vec<Annotation> = chips
        .into_iter()
        .map(|(_, _, chip)| chip)
        .filter(|chip| {
            let n = per_file.entry(chip.path.clone()).or_default();
            *n += 1;
            *n <= MAX_CHIPS_PER_FILE
        })
        .take(MAX_CHIPS)
        .collect();
    PluginAnnotations {
        view: "annotations".into(),
        scope: scope(impact, aggregate),
        shown: u32::try_from(annotations.len()).unwrap_or(u32::MAX),
        total,
        annotations,
    }
}
