//! Switching a built-in analysis off for a project removes it and its views and leaves the others.

use super::*;

#[test]
fn switching_structure_off_removes_it_and_its_tabs_and_leaves_the_other_analyses() {
    let off = BTreeSet::from(["structure".to_string()]);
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
        ["model", "refactorings", "tags", "ai-review"]
    );
    assert!(registry.analysis("structure").is_none());
    let views = registry.ids(PluginKind::View);
    assert!(!views.contains(&"structure-matrix"));
    assert!(!views.contains(&"structure-graph"));
    assert!(views.contains(&"ai-review-findings"));
}

#[test]
fn switching_tags_off_removes_the_architectural_map_tab() {
    let off = BTreeSet::from(["tags".to_string()]);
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
    assert!(registry.analysis("tags").is_none());
    assert!(
        !registry
            .ids(PluginKind::View)
            .contains(&"architectural-map")
    );
    assert!(registry.ids(PluginKind::View).contains(&"structure-graph"));
}
