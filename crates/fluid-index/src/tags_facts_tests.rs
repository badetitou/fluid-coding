use std::{fs, path::PathBuf};

use fluid_core::TagKind;

use super::*;
use crate::ModelIndex;

fn workspace(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("fluid-tags-{name}-{nanos}-{}", std::process::id()));
    for (dir, package) in [("alpha", "alpha-core"), ("beta", "beta")] {
        let crate_dir = root.join("crates").join(dir);
        fs::create_dir_all(crate_dir.join("src")).expect("crate dir");
        fs::write(
            crate_dir.join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\nversion = \"0.1.0\"\n"),
        )
        .expect("manifest");
    }
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\n  \"crates/*\", # all\n]\n",
    )
    .expect("root manifest");
    fs::write(
        root.join("crates/alpha/src/lib.rs"),
        "pub struct Graph;\npub fn add_edge() {}\npub fn find_all() { add_edge(); }\n",
    )
    .expect("lib.rs");
    fs::write(
        root.join("crates/beta/src/lib.rs"),
        "pub fn run() { alpha_core::add_edge(); }\n",
    )
    .expect("lib.rs");
    root
}

#[test]
fn members_come_from_the_workspace_manifest_with_their_package_names() {
    let root = workspace("members");
    let members = workspace_members(&root);
    let pairs: Vec<_> = members
        .iter()
        .map(|m| (m.name.as_str(), m.dir.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [("alpha-core", "crates/alpha/"), ("beta", "crates/beta/")]
    );
    assert!(
        workspace_members(&root.join("crates")).is_empty(),
        "not a workspace"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn the_model_reduces_to_kinds_files_parents_and_relations() {
    let root = workspace("facts");
    let index = ModelIndex::build(&root).expect("model");
    let members = workspace_members(&root);
    let facts = tag_facts(index.model(), &members);
    let find = |name: &str| facts.entities.iter().find(|e| e.name == name);
    let function = find("add_edge").expect("add_edge");
    assert_eq!(function.kind, TagKind::Function);
    assert_eq!(function.file.as_deref(), Some("crates/alpha/src/lib.rs"));
    assert!(function.parent.is_some(), "has a container");
    assert_eq!(find("Graph").expect("Graph").kind, TagKind::Type);
    let crates: Vec<_> = facts
        .entities
        .iter()
        .filter(|e| e.kind == TagKind::Crate)
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(
        crates,
        ["alpha", "beta"],
        "one crate entity per member directory"
    );
    assert!(
        facts.entities.iter().all(|e| e
            .parent
            .as_ref()
            .is_none_or(|p| facts.entities.iter().any(|x| &x.key == p))),
        "every parent is a kept entity"
    );
    let input = fluid_core::TagInput {
        defs: &fluid_core::TagDefinitions::default(),
        provided: &[],
        facts: &facts,
    };
    let resolution = fluid_core::resolve_all(&input);
    assert!(resolution.tags_of(&function.key).is_empty());
    fs::remove_dir_all(root).expect("cleanup");
}
