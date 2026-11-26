//! Additive bridge from fluid's `CodeGraph` to the canonical `badetitou/model` analyses.
//! fluid owns the wire contracts and the UI; cycles and impact live in `model-analysis`.
//! Every fact comes from the graph. See `docs/architecture-model-bridge.md`.

use fluid_core::{
    CodeGraph, EntityKind as FluidEntityKind, RelationKind as FluidRelationKind, SourceRange,
};
use model_analysis::{Analysis, Cycle, Direction, Impact, PropagateOptions, Propagation};
use model_core::{
    EntityId, EntityKind, KindId, LanguageId, Model, ModelBuilder, Provenance, Range, RelationKind,
    TraitMask,
};
use serde::{Deserialize, Serialize};

use crate::model_rows::{DegreeRow, UnusedRow, degree_rows, unused_rows};

/// Depth used by [`analyze`] when the caller does not give one. Matches `ImpactRequest`.
pub const DEFAULT_MAX_DEPTH: usize = 3;

/// One entity reached by a propagation, with its shortest distance from a seed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImpactRow {
    pub key: String,
    pub distance: usize,
    pub direction: Direction,
}

/// Result of the delegated analyses. Field names are camelCase on the wire.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelAnalysis {
    /// Cyclic components of two or more entities, each keyed and sorted lexicographically.
    /// Call edges are resolved by name by the language providers, so a cycle is a lead to check
    /// in the source, not a proof.
    pub cycles: Vec<Vec<String>>,
    /// Entities that belong to a multi-entity cycle.
    pub cyclic_entities: usize,
    /// Keys of entities with a self-edge (recursion, or a same-name call the provider could not
    /// tell apart), sorted.
    pub self_calls: Vec<String>,
    pub self_call_count: usize,
    /// Entity-level callers propagation from the changed symbols (entity hops, not cell hops).
    pub propagation: Vec<ImpactRow>,
    /// Highest fan-in plus fan-out first, capped at [`crate::model_rows::MAX_DEGREE_ROWS`].
    pub degrees: Vec<DegreeRow>,
    /// Isolated source entities (no incoming or outgoing use), capped at [`crate::model_rows::MAX_UNUSED_ROWS`].
    pub unused: Vec<UnusedRow>,
    /// Number of unused source entities before the cap.
    pub unused_count: usize,
    pub entity_count: usize,
    pub relation_count: usize,
    /// Reports a failed upstream analysis instead of guessing.
    pub warnings: Vec<String>,
}

/// Freeze a `CodeGraph` into a `model-core::Model`, keyed by fluid's stable `key`.
/// No `Package`/`Unknown` archetype exists in 0.8: they map to `Namespace` and the fine kind
/// `unknown` (`Variable` archetype). `Contains` becomes `Other("contains")` because containment is
/// a parent in model-core. Sites reuse the source range; unknown ranges assert without a site.
pub fn to_model(graph: &CodeGraph) -> Model {
    let mut builder = ModelBuilder::new();
    let unknown = builder.define_kind("unknown", EntityKind::Variable, TraitMask::EMPTY, None);
    let ids: Vec<EntityId> = graph
        .entities
        .iter()
        .map(|entity| {
            let kind = match entity.kind {
                FluidEntityKind::Package | FluidEntityKind::Namespace => {
                    KindId::of(EntityKind::Namespace)
                }
                FluidEntityKind::Class => KindId::of(EntityKind::Class),
                FluidEntityKind::Trait => KindId::of(EntityKind::Trait),
                FluidEntityKind::Interface => KindId::of(EntityKind::Interface),
                FluidEntityKind::Method => KindId::of(EntityKind::Method),
                FluidEntityKind::Field => KindId::of(EntityKind::Field),
                FluidEntityKind::File => KindId::of(EntityKind::File),
                FluidEntityKind::Unknown => unknown,
            };
            builder.entity_of_kind(&entity.key, kind, &entity.name)
        })
        .collect();

    for (id, entity) in ids.iter().zip(&graph.entities) {
        if let Some(language) = &entity.language {
            builder.set_language(*id, &LanguageId::new(language.clone()));
        }
        builder.set_external(*id, entity.external);
        if let (Some(file), Some(range)) = (&entity.file, entity.range) {
            builder.set_source(*id, file, model_range(range), None);
        }
        if let Some(parent) = &entity.parent_key {
            if let Some(parent_id) = builder.get(parent) {
                builder.set_parent(*id, Some(parent_id));
            }
        }
    }

    for relation in &graph.relations {
        let (Some(from), Some(to)) = (builder.get(&relation.from), builder.get(&relation.to))
        else {
            continue;
        };
        let kind = match relation.kind {
            FluidRelationKind::Calls => RelationKind::Calls,
            FluidRelationKind::References | FluidRelationKind::Remote => RelationKind::References,
            FluidRelationKind::Inherits | FluidRelationKind::Extends => RelationKind::Inherits,
            FluidRelationKind::Implements => RelationKind::Implements,
            FluidRelationKind::Imports => RelationKind::Imports,
            FluidRelationKind::Contains => RelationKind::Other("contains".into()),
        };
        match builder.range(from) {
            Some(site) => builder.occurrence(&kind, from, to, Provenance::Derived, site),
            None => builder.relate(&kind, from, to, Provenance::Derived),
        }
    }
    builder.build()
}

fn model_range(r: SourceRange) -> Range {
    Range::new(r.start_line, r.start_column, r.end_line, r.end_column)
}

/// Run cycles and impact at depth [`DEFAULT_MAX_DEPTH`]. `CodeGraph` carries no change set, so
/// seeds fall back to parentless entities; pass real changes to [`analyze_with_seeds`].
pub fn analyze(graph: &CodeGraph) -> ModelAnalysis {
    analyze_with_seeds(graph, &[], DEFAULT_MAX_DEPTH)
}

/// Like [`analyze`], with an explicit propagation depth.
pub fn analyze_with_depth(graph: &CodeGraph, max_depth: usize) -> ModelAnalysis {
    analyze_with_seeds(graph, &[], max_depth)
}

/// Run cycles and callers propagation from `changed_symbols`. Unknown keys are skipped; if none
/// resolve, the documented fallback is the model's parentless entities.
pub fn analyze_with_seeds(
    graph: &CodeGraph,
    changed_symbols: &[String],
    max_depth: usize,
) -> ModelAnalysis {
    let model = to_model(graph);
    let mut warnings = Vec::new();

    let cycles = Cycle::default().run(&model).unwrap_or_else(|error| {
        warnings.push(format!("cycles: {error}"));
        Default::default()
    });
    let mut cycle_keys: Vec<Vec<String>> = cycles
        .components
        .iter()
        .map(|component| {
            let mut keys: Vec<String> = component
                .iter()
                .filter_map(|id| model.entity(*id).map(|e| e.key().to_string()))
                .collect();
            keys.sort();
            keys
        })
        .collect();
    cycle_keys.sort();
    let (self_calls, cycle_keys): (Vec<_>, Vec<_>) = cycle_keys
        .into_iter()
        .partition(|component| component.len() == 1);
    let self_calls: Vec<String> = self_calls.into_iter().flatten().collect();
    let cyclic_entities = cycle_keys.iter().map(Vec::len).sum();

    let mut seeds: Vec<EntityId> = changed_symbols
        .iter()
        .filter_map(|key| model.by_key(key).map(|e| e.id()))
        .collect();
    if seeds.is_empty() {
        seeds = model.roots().map(|e| e.id()).collect();
    }
    seeds.sort_unstable();
    seeds.dedup();

    let propagation = Propagation {
        seeds,
        options: PropagateOptions {
            kinds: vec![RelationKind::Calls, RelationKind::References],
            direction: Direction::Callers,
            max_depth: Some(max_depth),
        },
    };
    let impact = propagation.run(&model).unwrap_or_else(|error| {
        warnings.push(format!("propagation: {error}"));
        Impact {
            distance: vec![usize::MAX; model.entity_count()],
            seeds: Vec::new(),
        }
    });
    let mut impact_rows: Vec<ImpactRow> = impact
        .reached()
        .filter_map(|(id, distance)| {
            model.entity(id).map(|entity| ImpactRow {
                key: entity.key().to_string(),
                distance,
                direction: Direction::Callers,
            })
        })
        .collect();
    impact_rows.sort_by(|left, right| left.key.cmp(&right.key));

    let degrees = degree_rows(&model, graph, &mut warnings);
    let (unused, unused_count) = unused_rows(&model, graph, &mut warnings);

    ModelAnalysis {
        cycles: cycle_keys,
        cyclic_entities,
        self_call_count: self_calls.len(),
        self_calls,
        propagation: impact_rows,
        degrees,
        unused,
        unused_count,
        entity_count: model.entity_count(),
        relation_count: model.relation_count(),
        warnings,
    }
}

#[cfg(test)]
#[path = "model_bridge_tests.rs"]
mod tests;
