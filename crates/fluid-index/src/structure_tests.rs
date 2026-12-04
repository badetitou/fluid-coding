//! Structure on a small real TypeScript repository: rules file, Model, matrix, graph and impact.

use std::{fs, path::PathBuf, process::Command};

use fluid_core::{StructureRulesSource, StructureState, StructureTier};

use crate::{ModelIndex, RULES_FILE, StructureAnalysis};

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

fn git(root: &PathBuf, args: &[&str]) {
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

/// A committed repository: `AccountComponent` calls `AccountService`.
fn repository(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("fluid-structure-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/account")).expect("dirs");
    fs::create_dir_all(root.join(".structure")).expect("rules dir");
    fs::write(root.join(RULES_FILE), RULES).expect("rules");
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
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "init"]);
    root
}

#[test]
fn matrix_graph_and_impact_come_from_the_same_model() {
    let root = repository("happy");
    let index = ModelIndex::build(&root).expect("model");
    let analysis = StructureAnalysis::compute(&index, "model:1");
    let matrix = analysis.matrix_response();
    assert_eq!(matrix.header.state, StructureState::Ready);
    assert_eq!(matrix.header.rules_source, Some(StructureRulesSource::File));
    let matrix = matrix.matrix.expect("matrix");
    let business = matrix
        .cells
        .iter()
        .find(|cell| cell.layer == "business")
        .expect("business cell");
    assert!(
        business
            .members
            .iter()
            .any(|key| key.contains("AccountService")),
        "members are Model keys: {:?}",
        business.members
    );
    assert!(
        !matrix.kind_edges.is_empty(),
        "the component uses the service"
    );

    let graph = analysis.graph_response().graph.expect("graph");
    assert_eq!(graph.nodes.len(), 2);
    assert!(index.model().by_key(&graph.nodes[0].key).is_some());

    let clean = analysis
        .impact_response(&index, None)
        .impact
        .expect("impact");
    assert!(clean.changed_entities.is_empty() && clean.reached.is_empty());

    fs::write(
        root.join("src/account/account.service.ts"),
        "export class AccountService {\n  load(): number {\n    return 2;\n  }\n}\n",
    )
    .expect("edit");
    let impact = analysis
        .impact_response(&index, None)
        .impact
        .expect("impact");
    assert_eq!(impact.changed_files, 1);
    assert_eq!(impact.changed_entities.len(), 1);
    assert!(impact.changed_entities[0].contains("AccountService"));
    assert_eq!(impact.reached.len(), 1, "{impact:?}");
    assert_eq!(impact.reached[0].name, "AccountComponent");
    assert_eq!(impact.reached[0].distance, 1);
    assert_eq!(impact.impacted_cells.len(), 1);
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn the_plugin_manifest_validates_and_registers_as_an_analysis() {
    let manifest = crate::structure_plugin_manifest();
    let mut registry = fluid_core::PluginRegistry::default();
    registry
        .register(manifest.clone(), fluid_core::PluginSource::Builtin)
        .expect("valid manifest");
    assert_eq!(
        registry.ids(fluid_core::PluginKind::Analysis),
        ["structure"]
    );
    assert_eq!(manifest.capabilities, ["matrix", "graph", "impact"]);
}

#[test]
fn an_invalid_rules_file_is_a_failed_state_with_a_code() {
    let root = repository("invalid");
    fs::write(root.join(RULES_FILE), "not = [valid").expect("rules");
    let index = ModelIndex::build(&root).expect("model");
    let response = StructureAnalysis::compute(&index, "model:1").matrix_response();
    assert_eq!(response.header.state, StructureState::Failed);
    assert_eq!(
        response.header.problem.expect("problem").code,
        "structure_rules_parse"
    );
    assert!(response.matrix.is_none());
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_rust_and_typescript_model_is_one_matrix_with_a_report_per_language() {
    let root = repository("mixed");
    fs::remove_file(root.join(RULES_FILE)).expect("use the built-in rules");
    fs::write(
        root.join("src/lib.rs"),
        "pub struct Gamma;\nimpl Gamma {\n    pub fn go(&self) {}\n}\n",
    )
    .expect("rust");
    fs::write(
        root.join("tool.py"),
        "class Helper:\n    def run(self):\n        pass\n",
    )
    .expect("python");
    let index = ModelIndex::build(&root).expect("model");
    let response = StructureAnalysis::compute(&index, "model:1").matrix_response();
    assert_eq!(response.header.state, StructureState::Ready);
    assert_eq!(
        response.header.rules_source,
        Some(StructureRulesSource::Builtin)
    );
    let matrix = response.matrix.expect("matrix");
    let tier = |language: &str| {
        matrix
            .languages
            .iter()
            .find(|report| report.language == language)
            .map(|report| report.tier)
    };
    assert_eq!(tier("rust"), Some(StructureTier::Dedicated));
    assert_eq!(tier("python"), Some(StructureTier::Generic));
    assert!(
        matrix
            .cells
            .iter()
            .flat_map(|cell| &cell.members)
            .any(|key| key.contains("Gamma")),
        "the Rust struct is placed"
    );
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_repository_that_does_not_ignore_the_cache_directory_still_builds_twice() {
    let root = repository("cache");
    let first = ModelIndex::build(&root).expect("cold build");
    assert!(root.join(".fluid-coding/cache/model").is_dir());
    drop(first);
    ModelIndex::build(&root).expect("warm build");
    fs::remove_dir_all(root).expect("cleanup");
}
