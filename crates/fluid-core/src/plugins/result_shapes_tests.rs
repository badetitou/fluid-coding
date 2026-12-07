use super::*;
use serde::{Deserialize, Serialize};

/// The shared fixture of the display shapes; the web reads the same cases.
const VIEWS: &str = include_str!("../../../../fixtures/contracts/plugin-result-views.json");

fn cases() -> Vec<serde_json::Value> {
    let fixture: serde_json::Value = serde_json::from_str(VIEWS).expect("fixture json");
    fixture["cases"].as_array().expect("cases").clone()
}

fn named(name: &str) -> serde_json::Value {
    cases()
        .into_iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no case `{name}`"))["data"]
        .clone()
}

fn round_trip<T: Serialize + for<'de> Deserialize<'de>>(data: &serde_json::Value) {
    let parsed: T = serde_json::from_value(data.clone()).expect("typed shape");
    assert_eq!(&serde_json::to_value(&parsed).expect("value"), data);
}

#[test]
fn every_valid_case_of_a_new_shape_round_trips_through_its_struct() {
    let mut seen = [0usize; 3];
    for case in cases() {
        let data = &case["data"];
        match case["shape"].as_str() {
            Some("groups") => {
                round_trip::<PluginGroups>(data);
                seen[0] += 1;
            }
            Some("annotations") => {
                round_trip::<PluginAnnotations>(data);
                seen[1] += 1;
            }
            Some("findings") => {
                round_trip::<PluginFindings>(data);
                seen[2] += 1;
            }
            _ => {}
        }
    }
    assert!(seen.iter().all(|count| *count >= 2), "{seen:?}");
}

#[test]
fn an_unknown_finding_state_does_not_parse() {
    let data = named("findings with an unknown state");
    assert!(serde_json::from_value::<PluginFindings>(data).is_err());
}

#[test]
fn an_empty_list_keeps_its_scope() {
    let parsed: PluginAnnotations =
        serde_json::from_value(named("annotations none found")).expect("parse");
    assert!(parsed.annotations.is_empty());
    assert!(!parsed.scope.is_empty());
}
