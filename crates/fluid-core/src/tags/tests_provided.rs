use serde_json::json;

use super::*;

#[test]
fn provided_ids_are_namespaced_by_the_plugin() {
    let set = parse_provided(
        "analysis-x",
        &json!({ "provided": [
            { "concept": "hotspot", "conceptName": "Hotspot", "scope": ["function"], "tag": "churn", "name": "High churn", "entities": ["a", "b", "a"] },
            { "concept": "hotspot", "tag": "cyclic", "color": "nope", "entities": ["b"] }
        ]}),
    )
    .unwrap();
    assert_eq!(set.concepts.len(), 1);
    assert_eq!(set.concepts[0].id, "analysis-x:hotspot");
    assert_eq!(set.concepts[0].name, "Hotspot");
    assert_eq!(set.concepts[0].source.as_deref(), Some("analysis-x"));
    assert_eq!(set.tags[0].id, "analysis-x:hotspot/churn");
    assert_eq!(set.tags[1].name, "cyclic");
    assert!(
        valid_color(&set.tags[1].color),
        "an unknown colour falls back to a hue"
    );
    assert_eq!(set.entity_count(), 2);
}

#[test]
fn invalid_provided_data_is_a_typed_error() {
    for bad in [
        json!({}),
        json!({ "provided": [{ "concept": "a b", "tag": "t" }] }),
        json!({ "provided": [{ "concept": "a", "tag": "t" }, { "concept": "a", "tag": "t" }] }),
    ] {
        let error = parse_provided("p", &bad).unwrap_err();
        assert_eq!(error.code, TagErrorCode::InvalidProvided, "{bad}");
    }
}

#[test]
fn adopting_snapshots_a_provided_tag_into_an_editable_copy() {
    let set = parse_provided(
        "p",
        &json!({ "provided": [{ "concept": "c", "tag": "t", "color": "storage", "entities": ["e1", "e2"] }] }),
    )
    .unwrap();
    let (tag, assignments) = adopt_provided(&set, "p:c/t", "mine", "t-copy").unwrap();
    assert_eq!(
        (tag.id.as_str(), tag.concept_id.as_str(), tag.color.as_str()),
        ("t-copy", "mine", "storage")
    );
    assert!(tag.source.is_none() && !tag.generated && tag.rules.is_empty());
    assert_eq!(assignments.len(), 2);
    assert_eq!(assignments[0].tag_id, "t-copy");
    assert_eq!(
        adopt_provided(&set, "p:c/x", "mine", "n").unwrap_err().code,
        TagErrorCode::UnknownTag
    );
}
