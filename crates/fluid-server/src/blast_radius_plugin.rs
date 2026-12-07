//! The built-in Blast Radius analysis (#294, ADR-0066): a chip per changed entity with how many
//! entities reach it, how many are unviewed, labelled approximate. It takes the same `AnalysisRequest`
//! any plugin would and answers the `annotations` display shape as plugin data. The walk is
//! `fluid_index::blast_radius`; the changed entities and the "N of M" totals are Structure's impact.

use std::sync::Arc;

use fluid_core::{
    AnalysisError, AnalysisFuture, AnalysisOutput, AnalysisPort, AnalysisRequest, AnalysisState,
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginPermission,
    PluginResult, PluginRuntime, StructureState, analysis_result as result,
};
use fluid_index::{BLAST_RADIUS_SOURCE, blast_radius};

use crate::{
    model_service::{ModelService, Snapshot},
    structure_service::StructureService,
};

pub(crate) fn blast_radius_manifest() -> PluginManifest {
    PluginManifest {
        id: BLAST_RADIUS_SOURCE.into(),
        label: "Blast Radius".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["annotations".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "model-index".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

pub(crate) struct BlastRadiusPlugin {
    model: Arc<ModelService>,
    structure: Arc<StructureService>,
}

impl BlastRadiusPlugin {
    pub(crate) fn new(model: Arc<ModelService>, structure: Arc<StructureService>) -> Self {
        Self { model, structure }
    }

    async fn annotations(&self, request: AnalysisRequest) -> Result<PluginResult, AnalysisError> {
        let answer = self.structure.impact(&self.model, request.base).await;
        let state = match answer.header.state {
            StructureState::Ready => AnalysisState::Ready,
            StructureState::Indexing => AnalysisState::Indexing,
            StructureState::Unsupported => AnalysisState::Unsupported,
            StructureState::Failed => AnalysisState::Failed,
        };
        let (Some(impact), StructureState::Ready) = (answer.impact, answer.header.state) else {
            let data = serde_json::to_value(answer.header.problem).unwrap_or_else(|error| {
                tracing::warn!(%error, "blast-radius: the problem could not be serialized");
                serde_json::Value::Null
            });
            return Ok(PluginResult { state, data });
        };
        let Snapshot::Ready { index, .. } = self.model.snapshot().await else {
            return Ok(PluginResult {
                state: AnalysisState::Indexing,
                data: serde_json::Value::Null,
            });
        };
        let review = request.review_state;
        let shape = tokio::task::spawn_blocking(move || {
            let index = index
                .lock()
                .inspect_err(|_| tracing::error!("blast-radius: the model lock is poisoned"))
                .ok()?;
            Some(blast_radius(index.model(), &impact, review.as_ref()))
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(|| {
            tracing::error!("blast-radius task stopped");
            AnalysisError::Internal {
                code: None,
                message: "the blast-radius analysis stopped before it finished".into(),
            }
        })?;
        let data = serde_json::to_value(&shape).map_err(|error| AnalysisError::Internal {
            code: None,
            message: format!("blast radius could not be written: {error}"),
        })?;
        Ok(PluginResult {
            state: AnalysisState::Ready,
            data,
        })
    }
}

impl AnalysisPort for BlastRadiusPlugin {
    fn manifest(&self) -> PluginManifest {
        blast_radius_manifest()
    }

    fn results(&self) -> Vec<String> {
        vec![result::BLAST_RADIUS_ANNOTATIONS.into()]
    }

    fn run<'a>(&'a self, request: AnalysisRequest) -> AnalysisFuture<'a> {
        Box::pin(async move {
            if request.result != result::BLAST_RADIUS_ANNOTATIONS {
                return Err(AnalysisError::UnknownResult {
                    plugin: BLAST_RADIUS_SOURCE.into(),
                    result: request.result,
                });
            }
            Ok(AnalysisOutput::Plugin(Box::new(
                self.annotations(request).await?,
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin() -> BlastRadiusPlugin {
        BlastRadiusPlugin::new(
            Arc::new(ModelService::default()),
            Arc::new(StructureService::default()),
        )
    }

    #[tokio::test]
    async fn a_model_that_is_not_ready_is_a_state_not_an_empty_answer() {
        let out = plugin()
            .run(AnalysisRequest::new(result::BLAST_RADIUS_ANNOTATIONS))
            .await
            .expect("answer");
        assert_ne!(out.state(), AnalysisState::Ready);
    }

    #[tokio::test]
    async fn another_result_name_is_unknown() {
        let error = plugin()
            .run(AnalysisRequest::new("blast-radius.other"))
            .await
            .expect_err("unknown");
        assert!(matches!(error, AnalysisError::UnknownResult { .. }));
    }

    fn git(root: &std::path::Path, args: &[&str]) {
        let ok = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .status()
            .expect("git")
            .success();
        assert!(ok, "git {args:?}");
    }

    #[tokio::test]
    async fn a_ready_model_answers_the_annotations_shape_with_the_whole_scope() {
        let root = std::env::temp_dir().join(format!("fluid-blast-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).expect("dirs");
        let source = "export function target(): number {\n  return 1;\n}\n";
        std::fs::write(root.join("src/t.ts"), source).expect("t");
        std::fs::write(
            root.join("src/u.ts"),
            "import { target } from './t';\nexport function user(): number {\n  return target();\n}\n",
        )
        .expect("u");
        git(&root, &["init", "-q"]);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-qm", "init"]);
        std::fs::write(
            root.join("src/t.ts"),
            "export function target(): number {\n  return 2;\n}\n",
        )
        .expect("edit");
        let plugin = plugin();
        plugin
            .model
            .activate(root.clone(), Arc::new(fluid_index::GitWorkspace))
            .await;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while plugin.model.status().await.state != fluid_core::ModelState::Ready {
            assert!(std::time::Instant::now() < deadline, "model never ready");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let out = plugin
            .run(AnalysisRequest::new(result::BLAST_RADIUS_ANNOTATIONS))
            .await
            .expect("answer");
        let AnalysisOutput::Plugin(answer) = out else {
            panic!("a plugin answer");
        };
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(answer.state, AnalysisState::Ready);
        assert_eq!(answer.data["view"], "annotations");
        let scope = answer.data["scope"].as_str().expect("scope");
        assert!(
            scope.contains("approximate") && scope.contains("stops at 200"),
            "{scope}"
        );
        for chip in answer.data["annotations"].as_array().expect("list") {
            assert_eq!(chip["approximate"], true);
            assert_eq!(chip["source"], "blast-radius");
        }
    }

    #[test]
    fn it_is_a_native_built_in_with_no_new_permission() {
        let manifest = blast_radius_manifest();
        assert_eq!(manifest.runtime, PluginRuntime::Native);
        assert_eq!(manifest.permissions, [PluginPermission::WorkspaceRead]);
        assert_eq!(plugin().results(), ["blast-radius.annotations"]);
    }
}
