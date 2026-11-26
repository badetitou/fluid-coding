//! `GET /api/model/analysis`: cycles, degrees, unused entities, entity-level propagation and the
//! signed delta against the PR/MR target branch (or `HEAD`) from the canonical `model-analysis`
//! engine (ADR-0033, ADR-0039). Computed once per generation; the client renders it and never
//! recomputes. `/api/impact` is not affected.

use std::{sync::Arc, time::Duration};

use axum::{Json, extract::State};
use fluid_index::{DEFAULT_MAX_DEPTH, ModelAnalysis, analyze_with_seeds};
use serde::{Deserialize, Serialize};

use crate::{
    AppState,
    error::ApiError,
    workspace::{BaselineSnapshot, BaselineView, WorkspaceSnapshot},
};

/// `current - baseline` for the counters shown in the Structure Analysis section.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisDelta {
    cycles: i64,
    cyclic_entities: i64,
    self_calls: i64,
    isolated: i64,
    entities: i64,
    relations: i64,
}

pub(crate) fn delta(current: &ModelAnalysis, baseline: &ModelAnalysis) -> AnalysisDelta {
    let difference = |now: usize, before: usize| now as i64 - before as i64;
    AnalysisDelta {
        cycles: difference(current.cycles.len(), baseline.cycles.len()),
        cyclic_entities: difference(current.cyclic_entities, baseline.cyclic_entities),
        self_calls: difference(current.self_call_count, baseline.self_call_count),
        isolated: difference(current.unused_count, baseline.unused_count),
        entities: difference(current.entity_count, baseline.entity_count),
        relations: difference(current.relation_count, baseline.relation_count),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnalysisResponse {
    generation: String,
    #[serde(flatten)]
    analysis: ModelAnalysis,
    baseline: BaselineView,
    delta: Option<AnalysisDelta>,
}

pub(crate) async fn analysis(
    State(state): State<AppState>,
) -> Result<Json<AnalysisResponse>, ApiError> {
    let workspace = state.workspace().await;
    let generation = workspace.generation.clone();
    let blocking_workspace = workspace.clone();
    let analysis = tokio::task::spawn_blocking(move || {
        blocking_workspace
            .analysis
            .get_or_init(|| {
                analyze_with_seeds(
                    &blocking_workspace.graph,
                    &blocking_workspace.changed_symbols,
                    DEFAULT_MAX_DEPTH,
                )
            })
            .clone()
    })
    .await
    .map_err(|error| ApiError::internal(format!("analysis task failed: {error}")))?;

    let baseline = workspace
        .baseline
        .get_or_init(|| resolve_baseline(&state, &workspace))
        .await;
    let delta = baseline
        .analysis
        .as_ref()
        .map(|before| delta(&analysis, before));
    Ok(Json(AnalysisResponse {
        generation,
        analysis,
        baseline: baseline.view.clone(),
        delta,
    }))
}

fn note(warnings: &[String]) -> Option<String> {
    (!warnings.is_empty()).then(|| warnings.join("; "))
}

fn none(reason: &str) -> BaselineSnapshot {
    BaselineSnapshot {
        view: BaselineView {
            source: "none".into(),
            reference: None,
            note: Some(reason.to_string()),
        },
        analysis: None,
    }
}

/// Resolve the open PR/MR target branch for the current local branch, fall back to `HEAD`, and
/// report an explicit miss when neither can be indexed. No count is invented on failure.
async fn resolve_baseline(
    state: &AppState,
    workspace: &Arc<WorkspaceSnapshot>,
) -> BaselineSnapshot {
    if workspace.data_source != "real" {
        return none("no git baseline in demo mode");
    }
    let Some(project) = state.inner.projects.read().await.active() else {
        return none("no active project");
    };
    let mut warnings = Vec::new();
    let branch = fluid_index::current_branch(&project, "main", &mut warnings).branch;

    if let Some(branch) = branch {
        let lookup = tokio::time::timeout(
            Duration::from_secs(3),
            state.forge().open_review_target(&branch),
        )
        .await;
        match lookup {
            Ok(Some(target)) => {
                let indexed = tokio::task::spawn_blocking({
                    let project = project.clone();
                    let target = target.clone();
                    move || fluid_index::analyze_baseline(&project, &target)
                })
                .await;
                match indexed {
                    Ok(Ok(baseline)) => {
                        return BaselineSnapshot {
                            view: BaselineView {
                                source: "review".into(),
                                reference: Some(target),
                                note: note(&warnings),
                            },
                            analysis: Some(baseline.analysis),
                        };
                    }
                    Ok(Err(error)) => warnings.push(format!(
                        "PR target `{target}` could not be indexed: {error}"
                    )),
                    Err(error) => warnings.push(format!("PR baseline task failed: {error}")),
                }
            }
            Ok(None) => {}
            Err(_) => warnings.push("forge review lookup timed out".into()),
        }
    }

    let indexed = tokio::task::spawn_blocking({
        let project = project.clone();
        move || fluid_index::analyze_baseline(&project, "HEAD")
    })
    .await;
    match indexed {
        Ok(Ok(baseline)) => BaselineSnapshot {
            view: BaselineView {
                source: "head".into(),
                reference: Some(baseline.reference),
                note: note(&warnings),
            },
            analysis: Some(baseline.analysis),
        },
        Ok(Err(error)) => {
            warnings.push(format!("HEAD baseline could not be indexed: {error}"));
            none(&warnings.join("; "))
        }
        Err(error) => {
            warnings.push(format!("HEAD baseline task failed: {error}"));
            none(&warnings.join("; "))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };

    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::AppState;

    const CYCLE: &str = "package demo;

public class Loop {
  public void ping() {
    pong();
  }
  public void pong() {
    ping();
  }
  public void lonely() {
  }
}
";

    fn config(root: &Path) {
        fs::create_dir_all(root.join(".fluid-coding")).expect("config dir");
        fs::write(
            root.join(".fluid-coding/project.json"),
            r#"{"version":1,"id":"model-fixture","name":"Model","repos":[{"key":"app","path":"."}]}"#,
        )
        .expect("manifest");
    }

    fn workspace() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("fluid-model-{nanos}-{}", std::process::id()));
        fs::create_dir_all(path.join("src")).expect("src");
        config(&path);
        fs::write(path.join("src/Loop.java"), CYCLE).expect("source");
        path
    }

    fn git(root: &Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "-c",
                "user.name=Fluid",
                "-c",
                "user.email=fluid@example.test",
            ])
            .args(args)
            .output()
            .expect("git");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    async fn get(path: &Path, uri: &str) -> (StatusCode, Value) {
        let state = AppState::try_new_in(path.to_path_buf()).expect("state");
        let response = crate::app(state)
            .oneshot(Request::get(uri).body(Body::empty()).expect("request"))
            .await
            .expect("response");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 4_000_000)
            .await
            .expect("body");
        (status, serde_json::from_slice(&bytes).expect("json"))
    }

    #[tokio::test]
    async fn serves_cycles_degrees_and_unused_for_a_real_workspace() {
        let path = workspace();
        let (status, body) = get(&path, "/api/model/analysis").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["generation"], "real:model-fixture");
        let cycles = body["cycles"].as_array().expect("cycles");
        assert_eq!(cycles.len(), 1, "{body}");
        let keys: Vec<&str> = cycles[0]
            .as_array()
            .expect("component")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(keys.iter().any(|k| k.ends_with("#Loop#ping")), "{keys:?}");
        assert!(keys.iter().any(|k| k.ends_with("#Loop#pong")), "{keys:?}");
        assert_eq!(body["cyclicEntities"], 2);
        assert_eq!(body["selfCallCount"], 0);
        assert!(body["propagation"].is_array());
        let degrees = body["degrees"].as_array().expect("degrees");
        assert!(degrees[0]["total"].as_u64().unwrap_or(0) >= 2, "{body}");
        let unused: Vec<&str> = body["unused"]
            .as_array()
            .expect("unused")
            .iter()
            .filter_map(|row| row["name"].as_str())
            .collect();
        assert_eq!(unused, vec!["lonely"], "{body}");
        assert_eq!(body["unusedCount"], 1);
        assert_eq!(body["baseline"]["source"], "none", "{body}");
        assert!(body["delta"].is_null(), "{body}");
        fs::remove_dir_all(path).expect("cleanup");
    }

    #[tokio::test]
    async fn reports_the_signed_delta_against_head() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("fluid-model-delta-{nanos}-{}", std::process::id()));
        fs::create_dir_all(path.join("src")).expect("src");
        config(&path);
        let committed = "package demo;

public class Loop {
  public void ping() {
    pong();
  }
  public void pong() {
    ping();
  }
}
";
        fs::write(path.join("src/Loop.java"), committed).expect("committed source");
        git(&path, &["init", "-q"]);
        git(&path, &["add", "src/Loop.java"]);
        git(&path, &["commit", "-q", "-m", "first"]);
        fs::write(path.join("src/Loop.java"), CYCLE).expect("working tree change");

        let (status, body) = get(&path, "/api/model/analysis").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["baseline"]["source"], "head", "{body}");
        assert_eq!(body["baseline"]["ref"], "HEAD", "{body}");
        assert_eq!(body["delta"]["isolated"], 1, "{body}");
        assert_eq!(body["delta"]["entities"], 1, "{body}");
        assert_eq!(body["delta"]["cycles"], 0, "{body}");
        assert_eq!(
            fs::read_to_string(path.join("src/Loop.java")).expect("checkout"),
            CYCLE
        );
        fs::remove_dir_all(path).expect("cleanup");
    }

    #[test]
    fn the_shared_fixture_round_trips_through_the_wire_types() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/contracts/model-analysis.json"
        ))
        .expect("fixture json");
        let analysis: fluid_index::ModelAnalysis =
            serde_json::from_value(fixture.clone()).expect("fixture matches ModelAnalysis");
        let response = super::AnalysisResponse {
            generation: fixture["generation"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            analysis,
            baseline: serde_json::from_value(fixture["baseline"].clone()).expect("baseline"),
            delta: serde_json::from_value(fixture["delta"].clone()).expect("delta"),
        };
        assert_eq!(serde_json::to_value(response).expect("serialize"), fixture);
    }

    #[tokio::test]
    async fn the_demo_workspace_answers_too() {
        let path = std::env::temp_dir().join(format!("fluid-model-demo-{}", std::process::id()));
        fs::create_dir_all(&path).expect("dir");
        let (status, body) = get(&path, "/api/model/analysis").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body["cycles"].is_array() && body["degrees"].is_array());
        assert_eq!(body["baseline"]["source"], "none", "{body}");
        assert!(body["delta"].is_null(), "{body}");
        fs::remove_dir_all(path).expect("cleanup");
    }

    #[test]
    fn delta_is_signed_current_minus_baseline() {
        let current: fluid_index::ModelAnalysis = serde_json::from_str(include_str!(
            "../../../../fixtures/contracts/model-analysis.json"
        ))
        .expect("fixture");
        let mut before = current.clone();
        before.cycles.clear();
        before.cyclic_entities = 0;
        before.unused_count = 3;
        before.entity_count = 7;
        let delta = super::delta(&current, &before);
        assert_eq!(delta.cycles, 1);
        assert_eq!(delta.cyclic_entities, 2);
        assert_eq!(delta.isolated, -2);
        assert_eq!(delta.entities, -2);
        assert_eq!(delta.relations, 0);
    }
}
