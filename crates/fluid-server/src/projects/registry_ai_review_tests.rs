//! The `aiReview` settings block (#319) survives the registry's patch and upsert like `verification`.

use std::{fs, path::PathBuf};

use fluid_core::{ProjectKind, Repo};

use super::{CreateProjectRequest, ProjectPatch, ProjectRegistry};

/// A workspace and a home under the temp directory, removed when dropped.
struct Sandbox {
    root: PathBuf,
    home: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let base = std::env::temp_dir().join(format!(
            "fluid-projects-ai-review-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let (root, home) = (base.join("workspace"), base.join("home"));
        fs::create_dir_all(&root).expect("workspace");
        fs::create_dir_all(&home).expect("home");
        Self { root, home }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if let Some(parent) = self.root.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

#[test]
fn a_settings_patch_keeps_the_ai_review_block_it_does_not_mention() {
    let sandbox = Sandbox::new();
    let mut registry =
        ProjectRegistry::in_home(&sandbox.root, sandbox.home.clone()).expect("registry");
    let block = fluid_core::ai_review::AiReviewSettings {
        max_files: Some(7),
        ..Default::default()
    };
    let request =
        |settings: fluid_core::ProjectSettings, root: &std::path::Path| CreateProjectRequest {
            id: "atlas".into(),
            name: "Atlas".into(),
            root: root.to_string_lossy().to_string(),
            kind: ProjectKind::Local,
            pharo_config: None,
            repos: vec![Repo {
                key: "web".into(),
                path: Some(".".into()),
                remote_url: None,
                default_branch: None,
                languages: Vec::new(),
                trust: None,
                trusted: true,
            }],
            settings,
            relations: Vec::new(),
            active_repo: None,
        };
    let with_block = fluid_core::ProjectSettings {
        ai_review: Some(block.clone()),
        ..Default::default()
    };
    registry
        .upsert(request(with_block, &sandbox.root))
        .expect("upsert");
    let patch = ProjectPatch {
        settings: Some(fluid_core::ProjectSettings {
            tags: vec!["x".into()],
            ..Default::default()
        }),
        ..ProjectPatch::default()
    };
    let patched = registry.patch("atlas", patch).expect("patch");
    assert_eq!(patched.settings.ai_review, Some(block.clone()));
    let again = registry
        .upsert(request(
            fluid_core::ProjectSettings::default(),
            &sandbox.root,
        ))
        .expect("upsert again");
    assert_eq!(again.settings.ai_review, Some(block));
    // The same id on another root starts from nothing.
    let elsewhere = sandbox.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("dir");
    let moved = registry
        .upsert(request(fluid_core::ProjectSettings::default(), &elsewhere))
        .expect("upsert elsewhere");
    assert_eq!(moved.settings.ai_review, None);
}
