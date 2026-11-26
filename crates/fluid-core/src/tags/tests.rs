use super::*;
use crate::model::EntityKind;
use std::collections::{BTreeMap, HashSet};

fn tag(key: &str, name: &str) -> TagAssignment {
    TagAssignment {
        version: 1,
        id: tag_id_for(key, name),
        target: TagTarget {
            key: key.into(),
            kind: EntityKind::Class,
            name: name.into(),
            file: None,
        },
        tags: BTreeMap::from([("layer".into(), TagValue::One("business".into()))]),
        note: None,
        provenance: TagProvenance {
            by: TagAuthor::Human,
            author: Some("benoit".into()),
            model: None,
            at: "2026-11-25T10:00:00Z".into(),
            confidence: None,
        },
        status: TagStatus::Accepted,
    }
}

#[test]
fn ids_are_stable_and_readable() {
    assert_eq!(
        tag_id_for("scip:TagStore", "TagStore"),
        tag_id_for("scip:TagStore", "TagStore")
    );
    assert!(tag_id_for("scip:TagStore", "TagStore").starts_with("tagstore-"));
    assert_ne!(tag_id_for("a", "TagStore"), tag_id_for("b", "TagStore"));
}

#[test]
fn detects_orphans_but_ignores_rejected_tags() {
    let mut rejected = tag("old", "Old");
    rejected.reject();
    let tags = vec![tag("known", "Known"), tag("gone", "Gone"), rejected];
    let known = HashSet::from(["known".to_string()]);
    let orphans = find_orphans(&tags, &known);
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].target.key, "gone");
}

#[test]
fn rejects_empty_keys_and_values() {
    let mut invalid = tag("", "Empty");
    assert_eq!(invalid.validate(), Err(TagError::EmptyKey));
    invalid.target.key = "k".into();
    invalid.target.name = " ".into();
    assert_eq!(invalid.validate(), Err(TagError::EmptyName));
    invalid.target.name = "Named".into();
    invalid
        .tags
        .insert("layer".into(), TagValue::One(" ".into()));
    assert_eq!(
        invalid.validate(),
        Err(TagError::EmptyValue("layer".into()))
    );
}

#[test]
fn rejects_blank_entries_in_multi_values_and_blank_tag_names() {
    let mut invalid = tag("k", "K");
    invalid.tags.insert(
        "concern".into(),
        TagValue::Many(vec!["core".into(), " ".into()]),
    );
    assert_eq!(
        invalid.validate(),
        Err(TagError::EmptyValue("concern".into()))
    );

    let mut blank_name = tag("k", "K");
    blank_name
        .tags
        .insert(" ".into(), TagValue::One("core".into()));
    assert_eq!(blank_name.validate(), Err(TagError::EmptyKeyName));

    let mut empty_list = tag("k", "K");
    empty_list
        .tags
        .insert("concern".into(), TagValue::Many(Vec::new()));
    assert_eq!(
        empty_list.validate(),
        Err(TagError::EmptyValue("concern".into()))
    );
}

#[test]
fn index_tracks_proposals() {
    let mut proposed = tag("proposed", "Proposed");
    proposed.status = TagStatus::Proposed;
    let index = TagIndex::from_tags([tag("accepted", "Accepted"), proposed]);
    assert_eq!(index.len(), 2);
    assert_eq!(index.proposals().count(), 1);
}
