//! `.fluid/matrix.json`: the repository's own layered spec, and the fallback on a broken file.

mod support;

use fluid_core::{Project, ProjectKind, ProjectManifest, ProjectSettings, Repo, build_matrix};
use fluid_index::load;
use support::TempWorkspace;

fn project(root: &str) -> Project {
    ProjectManifest {
        version: 1,
        id: "layered".into(),
        name: "Layered".into(),
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![Repo {
            key: "app".into(),
            path: Some(".".into()),
            remote_url: None,
            default_branch: None,
            languages: Vec::new(),
            trust: None,
            trusted: true,
        }],
        settings: ProjectSettings::default(),
        relations: Vec::new(),
    }
    .into_project(root.to_string(), None)
    .expect("valid project")
}

#[test]
fn the_repository_matrix_has_more_than_four_cells() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let data = load(&project(root)).expect("load fluid-coding itself");
    let matrix = build_matrix(&data.graph, &data.spec, &data.generation);
    let populated: Vec<&str> = matrix
        .cells
        .iter()
        .filter(|cell| cell.size > 0)
        .map(|cell| cell.id.as_str())
        .collect();
    assert!(populated.len() > 4, "populated cells: {populated:?}");
    assert!(data.spec.layers.len() > 4, "{:?}", data.spec.layers);
    assert!(
        !data
            .warnings
            .iter()
            .any(|warning| warning.contains("matrix.json ignored")),
        "{:?}",
        data.warnings
    );
    let layers: Vec<&str> = data.spec.layers.iter().map(|l| l.id.as_str()).collect();
    for expected in ["web-pages", "packages", "server", "index", "core"] {
        assert!(layers.contains(&expected), "{layers:?}");
    }
}

#[test]
fn an_invalid_matrix_file_falls_back_to_directory_buckets_with_a_warning() {
    let workspace = TempWorkspace::new("bad-matrix");
    workspace.write("src/App.ts", "export class App {}\n");
    workspace.write(".fluid/matrix.json", "{not json");
    let data = load(&project(&workspace.root.to_string_lossy())).expect("load");
    assert!(
        data.warnings
            .iter()
            .any(|warning| warning.contains("matrix.json ignored")),
        "{:?}",
        data.warnings
    );
    assert!(data.spec.layers.iter().any(|layer| layer.id == "src"));
}

#[test]
fn a_valid_matrix_file_assigns_layers_by_path_prefix() {
    let workspace = TempWorkspace::new("good-matrix");
    workspace.write("src/ui/App.ts", "export class App {}\n");
    workspace.write("src/core/Engine.ts", "export class Engine {}\n");
    workspace.write(
        ".fluid/matrix.json",
        r#"{"layers":[{"id":"ui","label":"UI","order":0,"paths":["src/ui/"]},{"id":"core","label":"Core","order":1,"paths":["src/core/"]}]}"#,
    );
    let data = load(&project(&workspace.root.to_string_lossy())).expect("load");
    let layers: Vec<&str> = data.spec.layers.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(layers, vec!["ui", "core"]);
    assert!(
        data.warnings
            .iter()
            .all(|w| !w.contains("matrix.json ignored"))
    );
}
