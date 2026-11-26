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
    assert_eq!(analysis.propagation.len(), 3);
    assert_eq!(analysis.propagation[0].key, "a");
    assert_eq!(analysis.propagation[0].distance, 1);
    assert_eq!(analysis.propagation[1].key, "b");
    assert_eq!(analysis.propagation[1].distance, 0);
    assert_eq!(analysis.propagation[2].key, "leaf");
    assert_eq!(analysis.propagation[2].distance, 2);
    assert!(
        analysis
            .propagation
            .iter()
            .all(|row| row.direction == Direction::Callers)
    );

    let shallow = analyze_with_seeds(&fixture(), &changed, 1);
    assert_eq!(shallow.propagation.len(), 2);
    assert!(shallow.propagation.iter().all(|row| row.distance <= 1));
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
        .propagation
        .iter()
        .map(|row| (row.key.as_str(), row.distance))
        .collect();
    assert_eq!(by_key, vec![("a", 0), ("b", 1), ("leaf", 0)]);
}

#[test]
fn degrees_rank_by_total_and_unused_skips_tests_and_connected_entities() {
    let mut graph = fixture();
    let mut lonely = CodeEntity::local("lonely", FluidEntityKind::Class, "Lonely");
    lonely.file = Some("src/lonely.rs".into());
    lonely.range = Some(SourceRange::new(0, 0, 1, 0));
    let mut spec = CodeEntity::local("spec", FluidEntityKind::Class, "Spec");
    spec.file = Some("src/lonely.test.ts".into());
    spec.role = fluid_core::EntityRole::Test;
    graph.entities.push(lonely);
    graph.entities.push(spec);

    let analysis = analyze(&graph);
    let ranked: Vec<(&str, usize, usize)> = analysis
        .degrees
        .iter()
        .map(|row| (row.key.as_str(), row.incoming, row.outgoing))
        .collect();
    assert_eq!(ranked, vec![("a", 2, 1), ("b", 1, 1), ("leaf", 0, 1)]);
    assert_eq!(analysis.degrees[0].total, 3);
    let unused: Vec<&str> = analysis.unused.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(unused, vec!["lonely"]);
    assert_eq!(analysis.unused_count, 1);
}

#[test]
fn self_calls_are_reported_apart_from_multi_entity_cycles() {
    let mut graph = fixture();
    graph
        .entities
        .push(CodeEntity::local("spin", FluidEntityKind::Method, "spin"));
    graph
        .relations
        .push(CodeRelation::new("spin", "spin", FluidRelationKind::Calls));
    let analysis = analyze(&graph);
    assert_eq!(
        analysis.cycles,
        vec![vec!["a".to_string(), "b".to_string()]]
    );
    assert_eq!(analysis.cyclic_entities, 2);
    assert_eq!(analysis.self_calls, vec!["spin".to_string()]);
    assert_eq!(analysis.self_call_count, 1);
}
