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
    /// Cyclic components, each keyed and sorted lexicographically.
    pub cycles: Vec<Vec<String>>,
    pub cyclic_entities: usize,
    pub impact: Vec<ImpactRow>,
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

    ModelAnalysis {
        cycles: cycle_keys,
        cyclic_entities: cycles.cyclic_entities,
        impact: impact_rows,
        entity_count: model.entity_count(),
        relation_count: model.relation_count(),
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluid_core::{CodeEntity, CodeRelation};

    fn fixture() -> CodeGraph {
        let mut a = CodeEntity::local("a", FluidEntityKind::Class, "A");
        a.language = Some("rust".into());
        a.file = Some("src/a.rs".into());
        a.range = Some(SourceRange::new(0, 0, 4, 0));
        let mut b = CodeEntity::local("b", FluidEntityKind::Trait, "B");
        b.file = Some("src/b.rs".into());
        b.range = Some(SourceRange::new(1, 0, 3, 0));
        b.parent_key = Some("a".into());
        let leaf = CodeEntity::local("leaf", FluidEntityKind::Unknown, "Leaf");
        CodeGraph::new(
            vec![a, b, leaf],
            vec![
                CodeRelation::new("a", "b", FluidRelationKind::Calls),
                CodeRelation::new("b", "a", FluidRelationKind::Calls),
                CodeRelation::new("leaf", "a", FluidRelationKind::Calls),
                CodeRelation::new("ghost", "a", FluidRelationKind::Calls),
                CodeRelation::new("a", "ghost", FluidRelationKind::References),
            ],
        )
    }

    #[test]
    fn mapping_is_faithful_and_unknown_endpoints_are_skipped() {
        let model = to_model(&fixture());
        assert_eq!(model.entity_count(), 3);
        assert_eq!(model.relation_count(), 3);
        let a = model.by_key("a").expect("a");
        assert_eq!(a.kind(), EntityKind::Class);
        assert_eq!(a.name(), "A");
        assert_eq!(a.language().map(LanguageId::as_str), Some("rust"));
        assert_eq!(a.range(), Some(Range::new(0, 0, 4, 0)));
        let b = model.by_key("b").expect("b");
        assert_eq!(b.kind(), EntityKind::Trait);
        assert_eq!(b.parent().map(|p| p.key()), Some("a"));
        assert_eq!(model.by_key("leaf").expect("leaf").kind_name(), "unknown");
        let call = model
            .relations()
            .find(|r| r.from().key() == "a" && r.to().key() == "b")
            .expect("a calls b");
        assert_eq!(call.provenance(), Provenance::Derived);
        assert_eq!(call.sites(), &[Range::new(0, 0, 4, 0)]);
        assert!(model.relations().all(|r| r.to().key() != "ghost"));
    }

    #[test]
    fn cycles_are_exact_and_sorted() {
        let analysis = analyze(&fixture());
        assert_eq!(
            analysis.cycles,
            vec![vec!["a".to_string(), "b".to_string()]]
        );
        assert_eq!(analysis.cyclic_entities, 2);
        assert!(analysis.warnings.is_empty());
    }

    #[test]
    fn impact_uses_changed_symbols_and_respects_depth() {
        let changed = vec!["b".to_string()];
        let analysis = analyze_with_seeds(&fixture(), &changed, DEFAULT_MAX_DEPTH);
        assert_eq!(analysis.impact.len(), 3);
        assert_eq!(analysis.impact[0].key, "a");
        assert_eq!(analysis.impact[0].distance, 1);
        assert_eq!(analysis.impact[1].key, "b");
        assert_eq!(analysis.impact[1].distance, 0);
        assert_eq!(analysis.impact[2].key, "leaf");
        assert_eq!(analysis.impact[2].distance, 2);
        assert!(
            analysis
                .impact
                .iter()
                .all(|row| row.direction == Direction::Callers)
        );

        let shallow = analyze_with_seeds(&fixture(), &changed, 1);
        assert_eq!(shallow.impact.len(), 2);
        assert!(shallow.impact.iter().all(|row| row.distance <= 1));
    }

    #[test]
    fn analysis_is_deterministic_and_falls_back_to_parentless_entities() {
        let first = analyze(&fixture());
        assert_eq!(first, analyze(&fixture()));
        assert_eq!(first, analyze_with_depth(&fixture(), DEFAULT_MAX_DEPTH));
        let json = serde_json::to_string(&first).expect("serialize");
        assert_eq!(
            serde_json::from_str::<ModelAnalysis>(&json).expect("deserialize"),
            first
        );
        assert_eq!(first.entity_count, 3);
        assert_eq!(first.relation_count, 3);
        let by_key: Vec<(&str, usize)> = first
            .impact
            .iter()
            .map(|row| (row.key.as_str(), row.distance))
            .collect();
        assert_eq!(by_key, vec![("a", 0), ("b", 1), ("leaf", 0)]);
    }
}
