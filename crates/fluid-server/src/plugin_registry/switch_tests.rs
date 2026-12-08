//! Switching a built-in analysis off for a project removes it and its views and leaves the others.

use super::*;

#[test]
fn switching_linked_tests_off_removes_it_and_leaves_the_other_analyses() {
    let off = BTreeSet::from(["linked-tests".to_string()]);
    let (registry, refused, _) = installed::build_in(
        None,
        Some(crate::analysis_plugins::standalone_analyses()),
        builtin_workspaces(),
        &off,
        &[],
        None,
        None,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        registry.ids(PluginKind::Analysis),
        [
            "model",
            "structure",
            "change-shape",
            "blast-radius",
            "ai-review"
        ]
    );
    assert!(registry.analysis("linked-tests").is_none());
    assert!(
        !registry
            .ids(PluginKind::View)
            .contains(&"linked-tests-report")
    );
    assert!(
        registry
            .ids(PluginKind::View)
            .contains(&"change-shape-groups")
    );
}

#[test]
fn switching_blast_radius_off_removes_it_and_leaves_the_other_analyses() {
    let off = BTreeSet::from(["blast-radius".to_string()]);
    let (registry, refused, _) = installed::build_in(
        None,
        Some(crate::analysis_plugins::standalone_analyses()),
        builtin_workspaces(),
        &off,
        &[],
        None,
        None,
    );
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(
        registry.ids(PluginKind::Analysis),
        [
            "model",
            "structure",
            "linked-tests",
            "change-shape",
            "ai-review"
        ]
    );
    assert!(registry.analysis("blast-radius").is_none());
}
