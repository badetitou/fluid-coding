//! The shared contract fixture `fixtures/contracts/ai-review.json`, read by the web contract tests too.

use serde_json::Value;

use super::*;
use crate::{AnalysisState, OnDemandIdle, PluginResult};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../fixtures/contracts/ai-review.json"
    ))
    .expect("fixture json")
}

#[test]
fn idle_and_running_are_results_of_an_on_demand_analysis_with_the_idle_shape() {
    let fixture = fixture();
    for (name, state) in [
        ("idle", AnalysisState::Idle),
        ("idleWithoutAgent", AnalysisState::Idle),
        ("running", AnalysisState::Running),
    ] {
        let result: PluginResult = serde_json::from_value(fixture[name].clone()).expect(name);
        assert_eq!(result.state, state, "{name}");
        let idle: OnDemandIdle = serde_json::from_value(result.data.clone()).expect(name);
        assert!(!idle.notice.is_empty() && !idle.limits.is_empty(), "{name}");
        assert_eq!(
            serde_json::to_value(&result).expect("json"),
            fixture[name],
            "{name}"
        );
    }
    assert_eq!(fixture["idleWithoutAgent"]["data"]["agent"], Value::Null);
}

#[test]
fn every_failure_code_of_the_fixture_is_one_the_kernel_serves() {
    let kernel = [
        AiReviewError::AgentUnavailable(String::new()),
        AiReviewError::Timeout(0),
        AiReviewError::NoChanges,
        AiReviewError::UnparseableAnswer(String::new()),
        AiReviewError::BudgetExceeded(String::new()),
        AiReviewError::Canceled,
        AiReviewError::AgentNotConfinable,
    ];
    let codes: Vec<&str> = kernel.iter().map(AiReviewError::code).collect();
    let fixture = fixture();
    let listed: Vec<&str> = fixture["failures"]
        .as_array()
        .expect("failures")
        .iter()
        .filter_map(|failure| failure["code"].as_str())
        .collect();
    assert_eq!(listed, codes);
}

#[test]
fn the_settings_defaults_and_clamping_are_the_ones_the_web_contract_states() {
    let settings = &fixture()["settings"];
    let budget = |value: &Value| {
        let parsed: AiReviewSettings = serde_json::from_value(value.clone()).expect("settings");
        serde_json::to_value(parsed.budget()).expect("budget")
    };
    assert_eq!(budget(&serde_json::json!({})), settings["defaults"]);
    assert_eq!(
        budget(&settings["clamped"]["input"]),
        settings["clamped"]["budget"]
    );
    for valid in settings["valid"].as_array().expect("valid") {
        assert!(serde_json::from_value::<AiReviewSettings>(valid.clone()).is_ok());
    }
}
