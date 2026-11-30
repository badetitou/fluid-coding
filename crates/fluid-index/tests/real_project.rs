//! End-to-end ingestion of a real, two-repository checkout built with std only.

mod support;

use fluid_core::{
    ImpactRequest, Project, ProjectKind, ProjectManifest, ProjectSettings, RelationKind, Repo,
    analyze_impact, build_matrix,
};
use fluid_index::{IndexError, load};
use support::TempWorkspace;

const TS: &str = "export interface View {\n  render(): void;\n}\nexport class App implements View {\n  id = 1;\n}\nexport function render() { return 1; }\nexport function helper() { return render(); }\n";
const JAVA: &str = "package com.demo;\n\npublic class Foo extends Base implements Shape {\n  public void bar() {\n    baz();\n  }\n  public void baz() { }\n}\n";
const ISSUE: &str = "---\nid: 1\ntitle: Ingest real files\nstatus: in-progress\ncreated: 2026-11-25\n---\n## Context\nReal indexing.\n";
const TAG: &str = "{\n  \"version\": 1,\n  \"id\": \"app-class-1\",\n  \"target\": { \"key\": \"src/App.tsx#App\", \"kind\": \"class\", \"name\": \"App\", \"file\": \"src/App.tsx\" },\n  \"tags\": { \"layer\": \"ui\" },\n  \"provenance\": { \"by\": \"human\", \"at\": \"2026-11-25T10:00:00Z\" }\n}\n";

fn repo(key: &str, path: &str, languages: &[&str]) -> Repo {
    Repo {
        key: key.into(),
        path: Some(path.into()),
        remote_url: None,
        default_branch: None,
        languages: languages.iter().map(|value| (*value).to_string()).collect(),
        trust: None,
        trusted: true,
    }
}

fn fixture() -> (TempWorkspace, Project) {
    let workspace = TempWorkspace::new("two-repos");
    workspace.write("apps/web/src/App.tsx", TS);
    workspace.write(
        "apps/web/src/ignored.js",
        "export function ignored() { return 0; }\n",
    );
    workspace.write("apps/web/.claude/issues/1-real-index.md", ISSUE);
    workspace.write("apps/web/.fluid/tags/app.json", TAG);
    workspace.write("apps/web/.fluid/tags/bad.json", "{not json}");
    workspace.write("crates/backend/src/Foo.java", JAVA);

    for path in ["apps/web", "crates/backend"] {
        workspace.git(path, &["init", "-q"]);
        workspace.git(path, &["add", "-A"]);
        workspace.git(
            path,
            &[
                "-c",
                "user.email=test@example.com",
                "-c",
                "user.name=Test",
                "commit",
                "-qm",
                "init",
            ],
        );
    }
    workspace.write(
        "apps/web/src/App.tsx",
        &format!("{TS}// real working-tree change\n"),
    );

    let manifest = ProjectManifest {
        version: 1,
        id: "real-index-fixture".into(),
        name: "Real index fixture".into(),
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![
            repo("web", "apps/web", &["typescript"]),
            repo("backend", "crates/backend", &["java"]),
        ],
        settings: ProjectSettings {
            plugins: vec!["typescript-native".into(), "java-native".into()],
            task_providers: vec!["local".into()],
            ..ProjectSettings::default()
        },
        relations: Vec::new(),
    };
    let project = manifest
        .into_project(workspace.root.to_string_lossy().to_string(), None)
        .expect("valid project");
    (workspace, project)
}

#[test]
fn builds_a_real_workspace_from_two_repositories() {
    let (_workspace, project) = fixture();
    let data = load(&project).expect("load real project");

    assert_eq!(data.generation, "real:real-index-fixture");
    let keys = data
        .graph
        .entities
        .iter()
        .map(|entity| entity.key.as_str())
        .collect::<Vec<_>>();
    assert!(keys.contains(&"web::src/App.tsx#App"), "{keys:?}");
    assert!(keys.contains(&"web::src/App.tsx#render"), "{keys:?}");
    assert!(keys.contains(&"backend::src/Foo.java#Foo#bar"), "{keys:?}");
    assert!(keys.contains(&"backend::package:com.demo"), "{keys:?}");
    assert!(!keys.iter().any(|key| key.contains("ignored")), "{keys:?}");
    assert!(!keys.iter().any(|key| key.contains("::web/")), "{keys:?}");

    assert!(data.graph.relations.iter().any(|relation| {
        relation.kind == RelationKind::Implements
            && relation.from == "web::src/App.tsx#App"
            && relation.to == "web::src/App.tsx#View"
    }));
    assert!(data.graph.relations.iter().any(|relation| {
        relation.kind == RelationKind::Extends && relation.from == "backend::src/Foo.java#Foo"
    }));

    assert_eq!(data.spec.domains, vec!["backend", "web"]);
    let layers = data
        .spec
        .layers
        .iter()
        .map(|layer| layer.id.as_str())
        .collect::<Vec<_>>();
    assert!(layers.contains(&"src"), "{layers:?}");
    assert!(layers.contains(&"root"), "{layers:?}");
    for entity in &data.graph.entities {
        assert!(
            data.spec
                .assignments
                .iter()
                .any(|assignment| assignment.key == entity.key
                    && layers.contains(&assignment.layer.as_str())),
            "missing assignment for {}",
            entity.key
        );
    }
    let matrix = build_matrix(&data.graph, &data.spec, &data.generation);
    assert!(matrix.warnings.is_empty(), "{:?}", matrix.warnings);
    assert!(matrix.cells.iter().any(|cell| {
        cell.id == "src:web"
            && cell
                .symbol_keys
                .contains(&"web::src/App.tsx#App".to_string())
    }));

    assert_eq!(data.changed.files, vec!["web/src/App.tsx"]);
    assert!(
        data.changed
            .symbols
            .contains(&"web::src/App.tsx#App".to_string()),
        "{:?}",
        data.changed.symbols
    );
    let impact = analyze_impact(
        &data.graph,
        &data.spec,
        &ImpactRequest {
            base: "main".into(),
            head: None,
            changed_files: data.changed.files.clone(),
            changed_symbols: Vec::new(),
            max_depth: 3,
        },
    );
    assert!(
        impact
            .changed_symbols
            .contains(&"web::src/App.tsx#App".to_string())
    );

    assert_eq!(data.tasks.len(), 1);
    assert_eq!(data.tasks[0].key, "local:1");
    assert_eq!(data.tasks[0].title, "Ingest real files");
    assert_eq!(data.tags.len(), 1);
    assert_eq!(data.tags[0].target.key, "web::src/App.tsx#App");
    assert_eq!(data.tags[0].target.file.as_deref(), Some("web/src/App.tsx"));
    assert!(
        data.warnings
            .iter()
            .any(|warning| warning.contains("invalid tag") && warning.contains("bad.json")),
        "{:?}",
        data.warnings
    );
}

#[test]
fn rejects_a_repo_path_outside_the_workspace() {
    let workspace = TempWorkspace::new("traversal");
    let project = Project {
        version: 1,
        id: "unsafe".into(),
        name: "Unsafe".into(),
        kind: ProjectKind::Local,
        pharo_config: None,
        workspace_root: workspace.root.to_string_lossy().to_string(),
        repos: vec![repo("web", "../outside", &["typescript"])],
        active_repo: "web".into(),
        settings: ProjectSettings::default(),
        relations: Vec::new(),
    };
    assert!(matches!(load(&project), Err(IndexError::InvalidProject(_))));
}
