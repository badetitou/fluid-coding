//! Budget check for the tag resolver (ADR-0070): 50k entities, five concepts, rules of every kind.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use fluid_core::{
    CrateMember, EntityFact, Tag, TagConcept, TagDefinitions, TagFacts, TagInput, TagKind, TagMode,
    TagRule, TagRuleSpec, resolve_all,
};

fn facts() -> TagFacts {
    let mut entities = Vec::new();
    let mut members = Vec::new();
    for c in 0..50 {
        let name = format!("crate{c}");
        members.push(CrateMember::conventional(&name));
        entities.push(EntityFact {
            key: name.clone(),
            name: name.clone(),
            kind: TagKind::Crate,
            file: Some(format!("crates/{name}/Cargo.toml")),
            parent: None,
        });
        for m in 0..20 {
            let module = format!("{name}/m{m}");
            let file = format!("crates/{name}/src/m{m}.rs");
            entities.push(EntityFact {
                key: module.clone(),
                name: format!("m{m}"),
                kind: TagKind::Module,
                file: Some(file.clone()),
                parent: Some(name.clone()),
            });
            for f in 0..48 {
                entities.push(EntityFact {
                    key: format!("{module}/f{f}"),
                    name: format!("find_{f}"),
                    kind: TagKind::Function,
                    file: Some(file.clone()),
                    parent: Some(module.clone()),
                });
            }
        }
    }
    TagFacts {
        entities,
        relations: Vec::new(),
        members,
    }
}

fn definitions() -> TagDefinitions {
    let specs = [
        TagRuleSpec::Crate {
            pattern: "crate1*".into(),
        },
        TagRuleSpec::Path {
            pattern: "crates/**/m1?.rs".into(),
        },
        TagRuleSpec::Name {
            pattern: "^find_".into(),
        },
        TagRuleSpec::Kind {
            kind: TagKind::Function,
        },
    ];
    let concepts = (0..5)
        .map(|i| TagConcept {
            id: format!("c{i}"),
            name: format!("c{i}"),
            description: String::new(),
            scope: TagKind::ALL.to_vec(),
            mode: if i % 2 == 0 {
                TagMode::Exclusive
            } else {
                TagMode::Multi
            },
            generator: None,
            source: None,
        })
        .collect();
    let tags = (0..5)
        .flat_map(|i| {
            specs.iter().enumerate().map(move |(j, spec)| Tag {
                id: format!("t{i}-{j}"),
                concept_id: format!("c{i}"),
                name: format!("t{i}-{j}"),
                color: "domain".into(),
                pattern: 0,
                description: String::new(),
                rules: vec![TagRule {
                    id: format!("r{i}-{j}"),
                    enabled: true,
                    spec: spec.clone(),
                }],
                source: None,
                generated: false,
            })
        })
        .collect();
    TagDefinitions {
        concepts,
        tags,
        ..TagDefinitions::default()
    }
}

fn bench(c: &mut Criterion) {
    let (facts, defs) = (facts(), definitions());
    c.bench_function("resolve 50k entities, 5 concepts", |b| {
        b.iter(|| {
            let input = TagInput {
                defs: &defs,
                provided: &[],
                facts: &facts,
            };
            black_box(resolve_all(&input))
        });
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
