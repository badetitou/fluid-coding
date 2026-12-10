//! The shared fixture `fixtures/contracts/tags.json` round-trips through the Rust types (the zod side
//! parses the same file in `packages/contracts/src/tags.test.ts`).

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use super::*;

fn fixture() -> Value {
    let text = include_str!("../../../../fixtures/contracts/tags.json");
    serde_json::from_str(text).expect("fixture is JSON")
}

fn round_trips<T: Serialize + DeserializeOwned>(name: &str) {
    let value = fixture()[name].clone();
    let typed: T = serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(
        serde_json::to_value(&typed).expect("serialize"),
        value,
        "{name}"
    );
}

#[test]
fn the_shared_fixture_round_trips_through_the_wire_types() {
    round_trips::<TagCatalog>("catalog");
    round_trips::<TagResolveResponse>("resolve");
    round_trips::<RulePreview>("preview");
    round_trips::<RulePreview>("previewError");
    round_trips::<TagReport>("report");
    round_trips::<TagInvalid>("invalid");
}

#[test]
fn the_catalog_builds_generated_tags_from_the_members() {
    let defs = TagDefinitions {
        concepts: vec![TagConcept {
            generator: Some(TagGenerator {
                template: "{crate}".into(),
            }),
            ..super::tests_support::concept("crate", &[TagKind::Crate], TagMode::Exclusive)
        }],
        ..TagDefinitions::default()
    };
    let members = [
        CrateMember::conventional("a"),
        CrateMember::conventional("b"),
    ];
    let catalog = build_catalog(defs, &[], Vec::new(), Vec::new(), &members);
    assert_eq!(catalog.generated_tags.len(), 2);
    assert_eq!(catalog.crates, ["a", "b"]);
}
