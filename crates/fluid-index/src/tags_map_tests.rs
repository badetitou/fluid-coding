use std::{collections::HashMap, fs, path::PathBuf};

use fluid_core::{TagOrigin, TagRef, TagsMap, TagsMapMode, TagsMapRequest};

use crate::{
    CrateTagSource, ModelIndex, ModelOptions, TagSource,
    tags_map::answer,
    tags_map_changed::ChangeCounts,
    tags_map_graph::{MapGraph, MapNode},
};

fn node(key: &str, kind: &str, parent: Option<u32>) -> MapNode {
    MapNode {
        key: key.into(),
        name: key.into(),
        kind: kind.into(),
        file: None,
        parent,
        children: Vec::new(),
        size: 1,
    }
}

/// `crate:a` > `a/m` > `a/m/f`, `a/m/g`; `crate:b` > `b/h`. Relations: f -> h (3), g -> h (2), h -> g (1).
fn sample() -> MapGraph {
    let mut graph = MapGraph::default();
    let shape = [
        ("crate:a", "crate", None),
        ("a/m", "module", Some(0)),
        ("a/m/f", "function", Some(1)),
        ("a/m/g", "function", Some(1)),
        ("crate:b", "crate", None),
        ("b/h", "function", Some(4)),
    ];
    for (index, (key, kind, parent)) in shape.into_iter().enumerate() {
        graph.nodes.push(node(key, kind, parent));
        graph.by_key.insert(key.into(), index as u32);
        match parent {
            Some(parent) => graph.nodes[parent as usize].children.push(index as u32),
            None => {
                graph.tops.push(index as u32);
                graph.crates.push(index as u32);
            }
        }
    }
    graph.nodes[0].size = 4;
    graph.nodes[1].size = 3;
    graph.nodes[4].size = 2;
    graph.relations = vec![(2, 5, 3), (3, 5, 2), (5, 3, 1)];
    graph
}

fn ask(graph: &MapGraph, roots: &[&str], expanded: &[&str], mode: TagsMapMode) -> TagsMap {
    ask_with(graph, roots, expanded, mode, &ChangeCounts::none(graph))
}

fn ask_with(
    graph: &MapGraph,
    roots: &[&str],
    expanded: &[&str],
    mode: TagsMapMode,
    changes: &ChangeCounts,
) -> TagsMap {
    let request = TagsMapRequest {
        roots: roots.iter().map(|key| key.to_string()).collect(),
        expanded: expanded.iter().map(|key| key.to_string()).collect(),
        mode,
    };
    answer(graph, &request, changes, &CrateTagSource, "g", vec![])
        .map
        .expect("a map")
}

fn keys(map: &TagsMap) -> Vec<&str> {
    map.nodes.iter().map(|node| node.key.as_str()).collect()
}

fn edge(map: &TagsMap, from: &str, to: &str) -> Option<u32> {
    map.edges
        .iter()
        .find(|edge| edge.from == from && edge.to == to)
        .map(|edge| edge.weight)
}

#[test]
fn the_default_seed_is_every_crate_and_collapsed_edges_sum_the_weights() {
    let graph = sample();
    let map = ask(&graph, &[], &[], TagsMapMode::Containment);
    assert_eq!(keys(&map), ["crate:a", "crate:b"]);
    assert!(map.nodes.iter().all(|node| node.expandable));
    assert_eq!(edge(&map, "crate:a", "crate:b"), Some(5));
    assert_eq!(edge(&map, "crate:b", "crate:a"), Some(1));
}

#[test]
fn expanding_a_container_draws_its_children_and_lifts_edges_one_level_down() {
    let graph = sample();
    let map = ask(&graph, &[], &["crate:a", "a/m"], TagsMapMode::Containment);
    assert_eq!(keys(&map), ["crate:a", "a/m", "a/m/f", "a/m/g", "crate:b"]);
    let module = &map.nodes[1];
    assert_eq!(module.parent.as_deref(), Some("crate:a"));
    assert!(!module.expandable);
    assert_eq!(edge(&map, "a/m/f", "crate:b"), Some(3));
    assert_eq!(edge(&map, "a/m/g", "crate:b"), Some(2));
    assert_eq!(edge(&map, "crate:b", "a/m/g"), Some(1));
    assert_eq!(
        edge(&map, "crate:a", "crate:b"),
        None,
        "no edge into the lifted level"
    );
}

#[test]
fn a_named_root_limits_the_map_and_a_root_inside_another_is_dropped() {
    let graph = sample();
    let map = ask(
        &graph,
        &["crate:b", "a/m", "crate:a"],
        &[],
        TagsMapMode::Containment,
    );
    assert_eq!(map.roots, ["crate:b", "crate:a"]);
    let only = ask(&graph, &["crate:b"], &[], TagsMapMode::Containment);
    assert_eq!(keys(&only), ["crate:b"]);
    assert!(only.edges.is_empty());
    let unknown = ask(&graph, &["nope"], &[], TagsMapMode::Containment);
    assert!(unknown.nodes.is_empty());
}

#[test]
fn tags_are_own_on_the_crate_and_inherited_below_it() {
    let graph = sample();
    let map = ask(
        &graph,
        &["crate:a"],
        &["crate:a", "a/m"],
        TagsMapMode::Containment,
    );
    let origin = |key: &str| {
        let node = map.nodes.iter().find(|node| node.key == key).expect("node");
        assert_eq!(node.tags.len(), 1, "{key}");
        assert_eq!(
            node.tags[0].tag_id,
            "crate:crate:a".replace("crate:crate:", "crate:")
        );
        node.tags[0].origin
    };
    assert_eq!(origin("crate:a"), TagOrigin::Own);
    assert_eq!(origin("a/m"), TagOrigin::Inherited);
    assert_eq!(origin("a/m/f"), TagOrigin::Inherited);
}

#[test]
fn changes_count_on_collapsed_boxes_and_flag_the_roots() {
    let graph = sample();
    let changes = ChangeCounts::from_touched(&graph, [2, 3, 5, 1]);
    // `a/m` holds touched children, so only `f` and `g` and `h` count.
    assert_eq!(changes.total(), 3);
    let map = ask_with(&graph, &[], &[], TagsMapMode::Containment, &changes);
    assert_eq!(map.nodes[0].changed_count, 2);
    assert_eq!(map.nodes[1].changed_count, 1);
    assert!(map.nodes.iter().all(|node| node.changed));
    assert_eq!(map.changed_roots, ["crate:a", "crate:b"]);
    let clean = ask(&graph, &[], &[], TagsMapMode::Containment);
    assert!(clean.nodes.iter().all(|node| !node.changed) && clean.changed_roots.is_empty());
}

#[test]
fn tag_mode_makes_one_node_per_tag_and_aggregates_member_relations() {
    let graph = sample();
    let changes = ChangeCounts::from_touched(&graph, [5]);
    let map = ask_with(&graph, &[], &[], TagsMapMode::Tag, &changes);
    assert_eq!(keys(&map), ["tag:crate:a", "tag:crate:b"]);
    assert_eq!(map.nodes[0].size, 4, "crate, module and two functions");
    assert_eq!(map.nodes[1].changed_count, 1);
    assert_eq!(edge(&map, "tag:crate:a", "tag:crate:b"), Some(5));
    assert_eq!(edge(&map, "tag:crate:b", "tag:crate:a"), Some(1));
}

#[test]
fn an_entity_without_a_tag_goes_to_the_untagged_group() {
    struct Nothing;
    impl TagSource for Nothing {
        fn resolve(&self, _: &[&str]) -> HashMap<String, Vec<TagRef>> {
            HashMap::new()
        }
    }
    let graph = sample();
    let request = TagsMapRequest {
        roots: vec![],
        expanded: vec![],
        mode: TagsMapMode::Tag,
    };
    let map = answer(
        &graph,
        &request,
        &ChangeCounts::none(&graph),
        &Nothing,
        "g",
        vec![],
    )
    .map
    .expect("map");
    assert_eq!(keys(&map), ["tag:untagged"]);
    assert!(
        map.edges.is_empty(),
        "relations inside one group are not edges"
    );
}

#[test]
fn an_expansion_over_the_node_cap_is_left_out_and_reported() {
    let mut graph = MapGraph::default();
    graph.nodes.push(node("crate:big", "crate", None));
    graph.by_key.insert("crate:big".into(), 0);
    graph.tops.push(0);
    graph.crates.push(0);
    for index in 1..=(crate::MAX_MAP_NODES as u32 + 5) {
        let key = format!("f{index}");
        graph.nodes.push(node(&key, "function", Some(0)));
        graph.by_key.insert(key, index);
        graph.nodes[0].children.push(index);
    }
    let map = ask(&graph, &[], &["crate:big"], TagsMapMode::Containment);
    assert!(map.capped);
    assert_eq!(map.nodes.len(), 1);
    assert!(map.nodes[0].expandable);
}

fn workspace() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("fluid-tags-map-{nanos}-{}", std::process::id()));
    for (name, source) in [
        (
            "core",
            "pub struct Graph;\nimpl Graph {\n    pub fn add(&self) {}\n}\npub fn build() -> Graph { Graph }\n",
        ),
        (
            "app",
            "pub fn run() {\n    let g = build();\n    g.add();\n}\n",
        ),
    ] {
        let dir = root.join("crates").join(name).join("src");
        fs::create_dir_all(&dir).expect("src dir");
        fs::write(
            root.join("crates").join(name).join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
        )
        .expect("manifest");
        fs::write(dir.join("lib.rs"), source).expect("source");
    }
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .expect("ws");
    root
}

#[test]
fn a_rust_workspace_becomes_crates_holding_modules_types_and_functions() {
    let root = workspace();
    let options = ModelOptions {
        languages: Some(vec!["rust".into()]),
        scip: false,
    };
    let index = ModelIndex::build_with(&root, options, std::sync::Arc::new(crate::GitWorkspace))
        .expect("model");
    let graph = MapGraph::build(index.model(), &root);
    let names: Vec<&str> = graph
        .crates
        .iter()
        .map(|node| graph.nodes[*node as usize].name.as_str())
        .collect();
    assert_eq!(names, ["app", "core"]);
    let core = graph.by_key["crate:core"];
    let file = graph.nodes[core as usize].children[0];
    assert_eq!(graph.nodes[file as usize].kind, "module");
    assert_eq!(
        graph.nodes[file as usize].file.as_deref(),
        Some("crates/core/src/lib.rs")
    );
    let below: Vec<(&str, &str)> = graph.nodes[file as usize]
        .children
        .iter()
        .map(|child| {
            let child = &graph.nodes[*child as usize];
            (child.name.as_str(), child.kind.as_str())
        })
        .collect();
    assert!(below.contains(&("Graph", "struct")), "{below:?}");
    assert!(below.contains(&("build", "function")), "{below:?}");
    // A method of `impl Graph` sits in the type, not beside it.
    let graph_type = graph.nodes[file as usize].children[0];
    let methods: Vec<&str> = graph.nodes[graph_type as usize]
        .children
        .iter()
        .map(|child| graph.nodes[*child as usize].name.as_str())
        .collect();
    assert_eq!(methods, ["add"]);
    let map = ask(&graph, &[], &[], TagsMapMode::Containment);
    assert_eq!(keys(&map), ["crate:app", "crate:core"]);
    assert!(
        edge(&map, "crate:app", "crate:core").is_some(),
        "{:?}",
        map.edges
    );
    fs::remove_dir_all(root).expect("cleanup");
}
