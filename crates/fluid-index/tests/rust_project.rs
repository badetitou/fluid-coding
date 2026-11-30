//! End-to-end ingestion of Rust sources from a real two-repository workspace.

mod support;

use fluid_core::{ProjectKind, ProjectManifest, ProjectSettings, Repo};
use fluid_index::load;
use support::TempWorkspace;

const RUST: &str = "pub struct Widget;\nimpl Widget {\n  pub fn render(&self) {}\n}\n";
const TS: &str = "export function boot() {}\n";

fn repo(key: &str, path: &str, language: &str) -> Repo {
    Repo {
        key: key.into(),
        path: Some(path.into()),
        remote_url: None,
        default_branch: None,
        languages: vec![language.into()],
        trust: None,
        trusted: true,
    }
}

fn fixture() -> (TempWorkspace, fluid_core::Project) {
    let workspace = TempWorkspace::new("rust-two-repos");
    workspace.write(
        "crates/core/Cargo.toml",
        "[package]\nname = \"core\"\nversion = \"0.1.0\"\n",
    );
    workspace.write("crates/core/src/lib.rs", RUST);
    workspace.write("apps/web/package.json", "{}");
    workspace.write("apps/web/src/index.ts", TS);
    for path in ["crates/core", "apps/web"] {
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
    let manifest = ProjectManifest {
        version: 1,
        id: "rust-index-fixture".into(),
        name: "Rust index fixture".into(),
        kind: ProjectKind::Local,
        pharo_config: None,
        repos: vec![
            repo("core", "crates/core", "rust"),
            repo("web", "apps/web", "typescript"),
        ],
        settings: ProjectSettings {
            plugins: vec!["rust-static".into(), "typescript-static".into()],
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
fn indexes_rust_symbols_from_real_files() {
    let (_workspace, project) = fixture();
    let data = load(&project).expect("load real project");
    let keys = data
        .graph
        .entities
        .iter()
        .map(|entity| entity.key.as_str())
        .collect::<Vec<_>>();
    assert!(keys.contains(&"core::src/lib.rs#Widget"), "{keys:?}");
    assert!(keys.contains(&"core::src/lib.rs#Widget#render"), "{keys:?}");
    assert!(keys.contains(&"web::src/index.ts#boot"), "{keys:?}");
    assert!(
        data.spec
            .assignments
            .iter()
            .any(|assignment| { assignment.key == "core::src/lib.rs#Widget#render" })
    );
}
