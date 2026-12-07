//! The words of Blast Radius chips and its scope line. Binding wording: "reached" (the relation kind is
//! not known), "none found" (never "no callers" or "safe"), "approximate" on every count.

use std::collections::BTreeMap;

use fluid_core::StructureImpact;

use crate::structure_impact::MAX_IMPACT_DEPTH;

pub(crate) const NAMES_SHOWN: usize = 3;
/// A detail is cut here, under the 500 characters the contract allows.
const DETAIL_CHARS: usize = 300;

/// What one walk found for a changed entity.
pub(crate) struct Reach<'a> {
    pub names: Vec<&'a str>,
    pub cells: Vec<&'a str>,
    /// Reaching entities in a file of the review that is unviewed or changed since viewed.
    pub unviewed: u32,
    /// Reaching entities in files the review does not list: they can never be viewed in it.
    pub outside: u32,
    pub total: u32,
    pub cut: bool,
    /// Entities whose path holds a name-matched (syntax-only) edge.
    pub weak: u32,
}

pub(crate) fn label(reach: &Reach<'_>, reviewed: bool) -> String {
    if reach.total == 0 {
        return "none found (approximate)".into();
    }
    let plus = if reach.cut { "+" } else { "" };
    let mut line = format!("{}{plus} reached", reach.total);
    if reviewed {
        line.push_str(&format!(", {} unviewed", reach.unviewed));
        if reach.outside > 0 {
            line.push_str(&format!(", {} outside the review", reach.outside));
        }
    }
    line.push_str(" (approximate)");
    line
}

pub(crate) fn layer_of(cell: &str) -> &str {
    cell.split(':').next().unwrap_or(cell)
}

/// `name count` for the three largest groups, largest first.
pub(crate) fn tally<'a>(items: impl Iterator<Item = &'a str>) -> String {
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

fn clip(mut text: String) -> String {
    if text.chars().count() > DETAIL_CHARS {
        text = text.chars().take(DETAIL_CHARS - 1).collect();
        text.push('\u{2026}');
    }
    text
}

/// Names of the nearest reaching entities and where they sit. The cell breakdown comes from the
/// reached list Structure returned, so it says "of the N listed" when that list was cut.
pub(crate) fn detail(reach: &Reach<'_>, aggregate: bool, impact: &StructureImpact) -> String {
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
    } else {
        let cut =
            usize::try_from(impact.reached_total).unwrap_or(usize::MAX) > impact.reached.len();
        let basis = if cut {
            format!(" (of the {} listed for the change)", impact.reached.len())
        } else {
            String::new()
        };
        if aggregate {
            let layers = tally(reach.cells.iter().map(|c| layer_of(c)));
            format!("; by layer{basis}: {layers}")
        } else {
            let cells = tally(reach.cells.iter().copied());
            format!("; in cells{basis}: {cells}")
        }
    };
    clip(format!("{listed}{tail}{by}"))
}

/// Chips the caps dropped, for the scope line.
pub(crate) struct Cuts {
    pub shown: u32,
    pub total: u32,
}

/// The scope line: depth, the approximate caveat, what a "200+" means, the change-wide totals and the
/// chips the caps cut.
pub(crate) fn scope(
    impact: &StructureImpact,
    aggregate: bool,
    cuts: &Cuts,
    per_entity: usize,
) -> String {
    let mut line = format!(
        "reached within {MAX_IMPACT_DEPTH} hops, approximate (name-matched edges); per changed entity the walk stops at {per_entity} entities, so \"{per_entity}+\" means cut; changed entities are not counted as reaching"
    );
    let listed = u32::try_from(impact.reached.len()).unwrap_or(u32::MAX);
    if impact.reached_total > listed {
        line.push_str(&format!(
            "; for the whole change Structure reached {} entities and listed {listed}",
            impact.reached_total
        ));
    } else {
        line.push_str(&format!(
            "; for the whole change Structure reached {} entities",
            impact.reached_total
        ));
    }
    if aggregate {
        let by = tally(impact.impacted_cells.iter().map(|c| layer_of(&c.id)));
        line.push_str(&format!(
            "; {} impacted cells, by layer ({by})",
            impact.impacted_cells.len()
        ));
    }
    if cuts.shown < cuts.total {
        line.push_str(&format!(
            "; showing {} of {} chips, {} cut by the per-file, size and count caps",
            cuts.shown,
            cuts.total,
            cuts.total - cuts.shown
        ));
    }
    line
}
