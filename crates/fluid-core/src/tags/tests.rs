use super::tests_support::*;
use super::*;
use TagKind::{Crate, Function, Module, Type};
use TagOrigin::{Inherited, Own, Provided, Rule};

fn crate_rule(pattern: &str) -> TagRuleSpec {
    TagRuleSpec::Crate {
        pattern: pattern.into(),
    }
}

fn defs(concepts: Vec<TagConcept>, tags: Vec<Tag>) -> TagDefinitions {
    TagDefinitions {
        concepts,
        tags,
        ..TagDefinitions::default()
    }
}

fn layer(tags: Vec<Tag>) -> TagDefinitions {
    defs(
        vec![concept(
            "layer",
            &[Crate, Module, Type, Function],
            TagMode::Exclusive,
        )],
        tags,
    )
}

#[test]
fn a_crate_rule_tags_the_crate_and_members_inherit() {
    let d = layer(vec![tag("domain", "layer", vec![crate_rule("core")])]);
    let r = resolve(&d, &[], &facts());
    assert_eq!(origins(&r, "core"), [("domain".into(), Rule)]);
    assert_eq!(
        origins(&r, "core/graph/add_edge"),
        [("domain".into(), Inherited)]
    );
    assert!(r.tags_of("cli").is_empty());
}

#[test]
fn the_longest_member_directory_wins_and_namespaces_derive_their_crate() {
    let mut f = facts();
    f.members.push(CrateMember {
        name: "core-extra".into(),
        dir: "crates/core/extra/".into(),
    });
    f.entities.push(EntityFact {
        key: "core/extra_fn".into(),
        name: "extra_fn".into(),
        kind: Function,
        file: Some("crates/core/extra/src/x.rs".into()),
        parent: Some("core".into()),
    });
    let ix = facts::FactIndex::new(&f);
    let at = |key: &str| ix.crate_name(ix.by_key[key]);
    assert_eq!(at("core/extra_fn"), Some("core-extra"));
    assert_eq!(at("core/graph"), Some("core"));
    assert_eq!(at("cli/ns"), Some("cli"), "from its descendants' files");
    f.entities.push(EntityFact {
        key: "scip cargo cli 0.1 lone/".into(),
        name: "lone".into(),
        kind: Module,
        file: None,
        parent: None,
    });
    let ix = facts::FactIndex::new(&f);
    assert_eq!(
        ix.crate_name(ix.by_key["scip cargo cli 0.1 lone/"]),
        Some("cli"),
        "from its key"
    );
}

#[test]
fn rules_by_path_name_kind_and_relation() {
    let f = facts();
    let scope = [Function];
    let hits = |spec: TagRuleSpec| {
        let p = preview_rule(&spec, &scope, &f, 10);
        assert!(p.error.is_none(), "{:?}", p.error);
        p.sample.into_iter().map(|e| e.key).collect::<Vec<_>>()
    };
    assert_eq!(
        hits(TagRuleSpec::Path {
            pattern: "crates/core/**".into()
        })
        .len(),
        2
    );
    assert_eq!(
        hits(TagRuleSpec::Path {
            pattern: "crates/{cli,x}/src/*.rs".into()
        }),
        ["cli/ns/main", "cli/find_all"]
    );
    assert_eq!(
        hits(TagRuleSpec::Name {
            pattern: "^find_".into()
        }),
        ["cli/find_all"]
    );
    assert_eq!(hits(TagRuleSpec::Kind { kind: Function }).len(), 4);
    let called = TagRuleSpec::Relation {
        relation: TagRelation::CalledBy,
        target: "core".into(),
    };
    assert!(
        hits(called).is_empty(),
        "nothing in core is called by core's own callees"
    );
    let called = TagRuleSpec::Relation {
        relation: TagRelation::CalledBy,
        target: "cli/ns".into(),
    };
    assert_eq!(hits(called), ["core/graph/add_edge"]);
    let deps = TagRuleSpec::Relation {
        relation: TagRelation::DependsOn,
        target: "core".into(),
    };
    assert_eq!(hits(deps), ["cli/ns/main", "cli/find_all"]);
}

#[test]
fn invalid_patterns_are_typed_errors_not_panics() {
    let f = facts();
    let code = |spec: TagRuleSpec| {
        preview_rule(&spec, &[Function], &f, 3)
            .error
            .map(|e| e.code)
    };
    assert_eq!(
        code(TagRuleSpec::Name {
            pattern: "(".into()
        }),
        Some(TagErrorCode::InvalidRegex)
    );
    assert_eq!(
        code(TagRuleSpec::Path {
            pattern: "a{b".into()
        }),
        Some(TagErrorCode::InvalidGlob)
    );
    assert_eq!(
        code(TagRuleSpec::Path {
            pattern: " ".into()
        }),
        Some(TagErrorCode::EmptyPattern)
    );
    let unknown = preview_rule(&crate_rule("nope-*"), &[Module], &f, 3);
    assert_eq!(
        unknown.warning.as_deref(),
        Some("Matches no workspace member.")
    );
}

#[test]
fn manual_beats_rules_which_beat_provided_in_an_exclusive_concept() {
    let mut d = layer(vec![
        tag("a", "layer", vec![crate_rule("core")]),
        tag("b", "layer", vec![crate_rule("core")]),
        tag("c", "layer", vec![]),
    ]);
    let set = parse_provided("p", &serde_json::json!({ "provided": [] })).unwrap();
    let r = resolve(&d, &[set], &facts());
    assert_eq!(
        origins(&r, "core"),
        [("a".into(), Rule)],
        "list order among rules"
    );
    assert_eq!(r.conflicts.len(), 1);
    assert_eq!(r.conflicts[0].tag_ids, ["a", "b"]);
    d.assignments.push(assign("c", "core"));
    let r = resolve(&d, &[], &facts());
    assert_eq!(origins(&r, "core"), [("c".into(), Own)]);
    assert!(r.conflicts.is_empty(), "a manual choice is not a conflict");
}

#[test]
fn a_member_rule_overrides_the_inherited_tag_and_multi_concepts_add_up() {
    let d = layer(vec![
        tag("domain", "layer", vec![crate_rule("core")]),
        tag(
            "query",
            "layer",
            vec![TagRuleSpec::Name {
                pattern: "^query$".into(),
            }],
        ),
    ]);
    let r = resolve(&d, &[], &facts());
    assert_eq!(origins(&r, "core/query"), [("query".into(), Rule)]);
    assert_eq!(
        origins(&r, "core/query/run_query"),
        [("query".into(), Inherited)]
    );
    let mut multi = d.clone();
    multi.concepts[0].mode = TagMode::Multi;
    let r = resolve(&multi, &[], &facts());
    assert_eq!(
        origins(&r, "core/query"),
        [("query".into(), Rule), ("domain".into(), Inherited)]
    );
}

#[test]
fn an_exclusion_is_per_tag_and_cuts_inheritance_below() {
    let mut d = defs(
        vec![concept(
            "c",
            &[Crate, Module, Type, Function],
            TagMode::Multi,
        )],
        vec![
            tag("x", "c", vec![crate_rule("core")]),
            tag("y", "c", vec![crate_rule("core")]),
        ],
    );
    d.exclusions.push(assign("x", "core/query"));
    let r = resolve(&d, &[], &facts());
    assert_eq!(origins(&r, "core/query"), [("y".into(), Inherited)]);
    assert_eq!(
        origins(&r, "core/query/run_query"),
        [("y".into(), Inherited)]
    );
    assert_eq!(origins(&r, "core/graph").len(), 2);
}

#[test]
fn inheritance_passes_through_entities_out_of_scope() {
    let d = defs(
        vec![concept("c", &[Module, Function], TagMode::Multi)],
        vec![tag(
            "t",
            "c",
            vec![TagRuleSpec::Path {
                pattern: "**/graph.rs".into(),
            }],
        )],
    );
    let mut d = d;
    d.assignments.push(assign("t", "core/graph"));
    let r = resolve(&d, &[], &facts());
    assert!(
        r.tags_of("core/graph/Graph").is_empty(),
        "a type is out of scope"
    );
    assert_eq!(origins(&r, "core/graph/add_edge"), [("t".into(), Rule)]);
}

#[test]
fn a_generator_makes_read_only_tags_per_member() {
    let mut c = concept("crate", &[Crate, Module], TagMode::Exclusive);
    c.generator = Some(TagGenerator {
        template: "crate:{crate}".into(),
    });
    let d = defs(vec![c.clone()], vec![]);
    let generated = generated_tags(&c, &facts().members);
    assert_eq!(generated[0].id, "crate:core");
    assert_eq!(generated[0].name, "crate:core");
    assert!(generated[0].generated);
    let r = resolve(&d, &[], &facts());
    assert_eq!(origins(&r, "core"), [("crate:core".into(), Rule)]);
    assert_eq!(
        origins(&r, "core/graph"),
        [("crate:core".into(), Inherited)]
    );
    assert_eq!(origins(&r, "cli/ns"), [("crate:cli".into(), Inherited)]);
}

#[test]
fn the_report_counts_conflicts_unmatched_and_orphans() {
    let mut d = layer(vec![tag("a", "layer", vec![crate_rule("core")])]);
    d.assignments.push(assign("a", "gone/entity"));
    let f = facts();
    let input = TagInput {
        defs: &d,
        provided: &[],
        facts: &f,
    };
    let report = build_report(&input, &resolve_all(&input));
    let c = &report.concepts[0];
    assert_eq!(c.in_scope, 10);
    assert_eq!(c.tags[0].carriers, 6);
    assert_eq!(c.tags[0].own, 1);
    assert_eq!(c.tags[0].inherited, 5);
    assert_eq!(c.unmatched, 4);
    assert_eq!(report.orphans, [assign("a", "gone/entity")]);
    assert_eq!(remove_orphans(&d, &f).assignments, []);
}

#[test]
fn validation_blocks_bad_rules_ids_and_dangling_assignments() {
    let mut bad = tag(
        "Bad Id",
        "missing",
        vec![TagRuleSpec::Name {
            pattern: "(".into(),
        }],
    );
    bad.color = "pink".into();
    let mut d = layer(vec![bad, tag("ok", "layer", vec![crate_rule("a*")])]);
    d.assignments.push(assign("nope", "core"));
    let codes: Vec<_> = validate_definitions(&d)
        .into_iter()
        .map(|e| e.code)
        .collect();
    for code in [
        TagErrorCode::InvalidId,
        TagErrorCode::UnknownConcept,
        TagErrorCode::InvalidColor,
        TagErrorCode::InvalidRegex,
        TagErrorCode::UnknownTag,
    ] {
        assert!(codes.contains(&code), "{code:?} in {codes:?}");
    }
    assert!(
        validate_definitions(&layer(vec![tag("ok", "layer", vec![crate_rule("a*")])])).is_empty()
    );
}

#[test]
fn a_disabled_rule_matches_nothing_but_is_still_reported() {
    let mut d = layer(vec![tag("a", "layer", vec![crate_rule("core")])]);
    d.tags[0].rules[0].enabled = false;
    let r = resolve(&d, &[], &facts());
    assert!(r.tags_of("core").is_empty());
    assert_eq!(r.rules[0].matches, 1);
}

#[test]
fn provided_tags_rank_below_rules_and_respect_the_provider_switch() {
    let data = serde_json::json!({ "provided": [
        { "concept": "layer", "tag": "entry", "entities": ["core", "cli"] }
    ]});
    let set = parse_provided("an", &data).unwrap();
    let mut d = layer(vec![tag("a", "layer", vec![crate_rule("core")])]);
    d.concepts.clear();
    let r = resolve(&d, std::slice::from_ref(&set), &facts());
    assert_eq!(origins(&r, "core"), [("an:layer/entry".into(), Provided)]);
    d.providers.push(TagProviderSetting {
        id: "an".into(),
        enabled: false,
    });
    let r = resolve(&d, &[set], &facts());
    assert!(
        r.tags_of("core").is_empty(),
        "a disabled provider applies nothing"
    );
}

#[test]
fn unique_ids_are_slugs_with_a_suffix_on_collision() {
    assert_eq!(unique_id("High churn", |_| false), "high-churn");
    assert_eq!(unique_id("***", |_| false), "tag");
    let taken = |id: &str| id == "a" || id == "a-2";
    assert_eq!(unique_id("A", taken), "a-3");
    assert!(valid_user_id(&unique_id("Elephant 7", |_| false)));
}
