//! The map over a real Model and a real git checkout: crates become boxes, relations are lifted, and an
//! uncommitted edit reads as a changed entity (ADR-0081).

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use fluid_core::{
    AnalysisOutput, AnalysisPort, AnalysisRequest, StructureState, TagsMapResponse,
    analysis_result as result,
};
use fluid_index::GitWorkspace;
use serde_json::json;

use crate::{
    model_service::{ModelService, Snapshot},
    tags_map_service::TagsMapPlugin,
};

fn git(root: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .status()
        .expect("git")
        .success();
    assert!(ok, "git {args:?}");
}

/// A committed workspace of two crates: `app::run` calls `core::build`.
fn repository() -> PathBuf {
    let root = std::env::temp_dir().join(format!("fluid-tags-map-service-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (name, source) in [
        ("core", "pub fn build() -> u32 {\n    1\n}\n"),
        ("app", "pub fn run() -> u32 {\n    build()\n}\n"),
    ] {
        let dir = root.join("crates").join(name);
        fs::create_dir_all(dir.join("src")).expect("dirs");
        fs::write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
        )
        .expect("manifest");
        fs::write(dir.join("src/lib.rs"), source).expect("source");
    }
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);
    root
}

async fn ready_model(root: &Path) -> Arc<ModelService> {
    let model = Arc::new(ModelService::default());
    model
        .activate(root.to_path_buf(), Arc::new(GitWorkspace))
        .await;
    for _ in 0..400 {
        if matches!(model.snapshot().await, Snapshot::Ready { .. }) {
            return model;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the Model did not become ready");
}

async fn ask(plugin: &TagsMapPlugin, body: serde_json::Value) -> TagsMapResponse {
    let request = AnalysisRequest::new(result::TAGS_MAP).with_params(Some(body));
    match plugin.run(request).await.expect("an answer") {
        AnalysisOutput::TagsMap(response) => *response,
        other => panic!("not a map: {other:?}"),
    }
}

#[tokio::test]
async fn crates_are_boxes_with_lifted_relations_and_an_edit_reads_as_changed() {
    let root = repository();
    let model = ready_model(&root).await;
    let plugin = TagsMapPlugin::new(model.clone());

    let clean = ask(&plugin, json!({ "mode": "containment" })).await;
    assert_eq!(clean.header.state, StructureState::Ready);
    let map = clean.map.expect("map");
    let keys: Vec<&str> = map.nodes.iter().map(|node| node.key.as_str()).collect();
    assert_eq!(keys, ["crate:app", "crate:core"]);
    assert!(
        map.nodes
            .iter()
            .all(|node| node.expandable && !node.changed)
    );
    assert!(map.changed_roots.is_empty());
    assert!(
        map.edges
            .iter()
            .any(|edge| edge.from == "crate:app" && edge.to == "crate:core"),
        "{:?}",
        map.edges
    );

    let expanded = ask(
        &plugin,
        json!({ "mode": "containment", "expanded": ["crate:core"] }),
    )
    .await
    .map
    .expect("map");
    let file = expanded.nodes.iter().find(|node| node.kind == "module");
    assert_eq!(
        file.and_then(|node| node.parent.as_deref()),
        Some("crate:core")
    );

    let tagged = ask(&plugin, json!({ "mode": "tag" }))
        .await
        .map
        .expect("map");
    assert_eq!(tagged.nodes.len(), 2);
    assert!(tagged.nodes.iter().all(|node| node.kind == "tag"));

    // An uncommitted edit of `build` reaches the next generation as a changed entity, once.
    fs::write(
        root.join("crates/core/src/lib.rs"),
        "pub fn build() -> u32 {\n    2\n}\n",
    )
    .expect("edit");
    model.refresh().await.expect("refresh");
    let changed = ask(
        &plugin,
        json!({ "mode": "containment", "expanded": ["crate:core"] }),
    )
    .await
    .map
    .expect("map");
    assert_eq!(changed.changed_roots, ["crate:core"]);
    let core = changed.nodes.iter().find(|node| node.key == "crate:core");
    assert_eq!(core.map(|node| node.changed_count), Some(1));
    let untouched = changed.nodes.iter().find(|node| node.key == "crate:app");
    assert_eq!(untouched.map(|node| node.changed), Some(false));
    fs::remove_dir_all(root).expect("cleanup");
}

/// Two `impl` blocks of one type in one module, with the type declared elsewhere: each block found the
/// other as its owner and the map recursed forever (found on a real Model, `impl Model` twice in a file).
#[tokio::test]
async fn two_impl_blocks_of_one_type_do_not_loop_the_map() {
    let root = std::env::temp_dir().join(format!("fluid-tags-map-impls-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("crates/shapes");
    fs::create_dir_all(dir.join("src")).expect("dirs");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"shapes\"\nversion = \"0.1.0\"\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "pub mod shapes;\npub struct Square(pub u32);\n",
    )
    .expect("lib");
    fs::write(
        dir.join("src/shapes.rs"),
        "use crate::Square;\n\nimpl Square {\n    pub fn side(&self) -> u32 {\n        self.0\n    }\n}\n\nimpl Square {\n    pub fn area(&self) -> u32 {\n        self.side() * self.side()\n    }\n}\n",
    )
    .expect("source");
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);

    let model = ready_model(&root).await;
    let plugin = TagsMapPlugin::new(model);
    let answer = ask(
        &plugin,
        json!({ "mode": "containment", "expanded": ["crate:shapes"] }),
    )
    .await;
    assert_eq!(answer.header.state, StructureState::Ready);
    assert!(
        answer
            .map
            .expect("map")
            .nodes
            .iter()
            .any(|node| node.key == "crate:shapes")
    );
    let _ = fs::remove_dir_all(&root);
}
