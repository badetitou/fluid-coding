//! Structure's graph follows the project's show-all choice: capped by default, every node and edge
//! when the choice is on, and recomputed when it flips within the same Model generation.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use fluid_core::{PluginSettings, StructureGraph};
use fluid_index::{GitWorkspace, write_plugin_settings};

use crate::{
    model_service::{ModelService, Snapshot},
    structure_service::StructureService,
};

const RULES: &str = r#"
[[layer]]
id = "ui"
label = "ui"
order = 0

[[layer]]
id = "business"
label = "business"
order = 1

[[rule]]
layer = "ui"
name_suffix = ["Component"]

[[rule]]
layer = "business"
name_suffix = ["Service"]

[domain]
strategy = "auto"
after = "src/"
strip_suffixes = ["Component", "Service"]
fallback = "misc"
"#;

/// A committed repository with a rules file: `AccountComponent` calls `AccountService`.
fn repository(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "fluid-structure-service-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/account")).expect("dirs");
    fs::create_dir_all(root.join(".structure")).expect("rules dir");
    fs::write(root.join(".structure/rules.toml"), RULES).expect("rules");
    fs::write(
        root.join("src/account/account.service.ts"),
        "export class AccountService {\n  load(): number {\n    return 1;\n  }\n}\n",
    )
    .expect("service");
    fs::write(
        root.join("src/account/account.component.ts"),
        "import { AccountService } from './account.service';\nexport class AccountComponent {\n  constructor(private service: AccountService) {}\n  show(): number {\n    return this.service.load();\n  }\n}\n",
    )
    .expect("component");
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec![
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "init",
        ],
    ] {
        let ok = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(&args)
            .status()
            .expect("git")
            .success();
        assert!(ok, "git {args:?}");
    }
    root
}

/// A Model of `root` that is ready, waited for.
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

fn set_show_all(root: &Path, show_all: bool) {
    let mut settings = PluginSettings::default();
    settings.set_show_all_nodes(show_all);
    write_plugin_settings(root, &settings).expect("settings");
}

async fn graph(service: &StructureService, model: &ModelService) -> (String, StructureGraph) {
    let response = service.graph(model).await;
    (
        response.header.generation.clone(),
        response.graph.expect("graph"),
    )
}

#[tokio::test]
async fn without_a_settings_root_the_graph_keeps_the_cap() {
    let root = repository("no-root");
    let model = ready_model(&root).await;
    let (_, graph) = graph(&StructureService::default(), &model).await;
    assert!(!graph.show_all_nodes);
    assert!(!graph.capped, "two nodes are under the cap");
    assert_eq!(graph.nodes.len() as u32, graph.total_nodes);
    fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn the_show_all_setting_recomputes_the_graph_within_one_generation() {
    let root = repository("flip");
    let model = ready_model(&root).await;
    let service = StructureService::default();
    service.follow(Some(root.clone())).await;

    let (generation, capped) = graph(&service, &model).await;
    assert!(
        !capped.show_all_nodes,
        "the setting is absent, so the cap applies"
    );

    set_show_all(&root, true);
    let (after_on, all) = graph(&service, &model).await;
    assert_eq!(after_on, generation, "the Model did not change");
    assert!(all.show_all_nodes, "the flip reached the next answer");
    assert!(!all.capped);
    assert_eq!(all.nodes.len() as u32, all.total_nodes);
    assert_eq!(all.edges.len() as u32, all.total_edges);

    set_show_all(&root, false);
    let (after_off, back) = graph(&service, &model).await;
    assert_eq!(after_off, generation);
    assert!(
        !back.show_all_nodes,
        "turning it off restores the capped mode"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[tokio::test]
async fn an_unreadable_settings_file_keeps_the_cap() {
    let root = repository("broken");
    let model = ready_model(&root).await;
    let service = StructureService::default();
    service.follow(Some(root.clone())).await;
    fs::create_dir_all(root.join(".fluid")).expect("fluid dir");
    fs::write(root.join(".fluid/plugins.json"), "{ not json").expect("broken settings");
    let (_, graph) = graph(&service, &model).await;
    assert!(!graph.show_all_nodes, "a broken file never lifts the cap");
    fs::remove_dir_all(root).expect("cleanup");
}
