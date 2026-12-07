//! The `linked-tests.report` table: changed entities, the test that reaches each, and what the
//! reviewer has seen (#290, ADR-0066). Wording is binding: "linked tests found", "none linked:
//! unknown", never "untested"; a path that holds a name-matched edge is labelled "approximate".

use std::collections::HashMap;

use fluid_core::{
    AnalysisState, CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest,
    PluginPermission, PluginResult, PluginRuntime, ReviewState, ReviewStatus,
};
use model_factory::core::Model;
use serde_json::{Value, json};

use crate::linked_tests::{
    MAX_TEST_HOPS, TEST_RULE, TestLink, TestWalk, in_tests, walk_from_tests,
};

/// Id of the built-in linked-tests plugin.
pub const LINKED_TESTS_PLUGIN_ID: &str = "linked-tests";

/// Rows listed; `total` always counts all of them.
pub const MAX_LINKED_ROWS: usize = 500;

/// The built-in manifest, registered like `model` and `structure`. No new permission.
pub fn linked_tests_plugin_manifest() -> PluginManifest {
    PluginManifest {
        id: LINKED_TESTS_PLUGIN_ID.into(),
        label: "Linked tests".into(),
        kind: PluginKind::Analysis,
        version: "0.1.0".into(),
        capabilities: vec!["report".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "model-index".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: Vec::new(),
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

const COLUMNS: [&str; 7] = [
    "changed entity",
    "file",
    "linked tests",
    "nearest test",
    "hops",
    "edges",
    "viewed",
];

struct Row {
    rank: u8,
    path: String,
    name: String,
    cells: Vec<Value>,
}

fn status_word(status: ReviewStatus) -> &'static str {
    match status {
        ReviewStatus::Unviewed => "unviewed",
        ReviewStatus::Viewed => "viewed",
        ReviewStatus::Skimmed => "skimmed",
        ReviewStatus::Changed => "changed since viewed",
    }
}

fn unseen(status: Option<ReviewStatus>) -> bool {
    matches!(status, Some(ReviewStatus::Unviewed | ReviewStatus::Changed))
}

/// Unseen with no link first, then no link, then unseen, then the rest.
fn rank(linked: bool, status: Option<ReviewStatus>) -> u8 {
    match (linked, unseen(status)) {
        (false, true) => 0,
        (false, false) => 1,
        (true, true) => 2,
        (true, false) => 3,
    }
}

fn row(
    model: &Model,
    walk: &TestWalk,
    key: &str,
    status: &HashMap<&str, ReviewStatus>,
    reviewed: bool,
) -> Option<Row> {
    let entity = model.by_key(key)?;
    if in_tests(entity) {
        return None;
    }
    let path = entity.file().unwrap_or_default().to_string();
    let seen = reviewed.then(|| {
        status
            .get(path.as_str())
            .copied()
            .unwrap_or(ReviewStatus::Unviewed)
    });
    let link: Option<&TestLink> = walk.link(model, key);
    let (found, test, hops, edges) = match link {
        Some(link) => (
            "found",
            Value::from(format!("{} ({})", link.test, link.test_file)),
            Value::from(link.hops),
            Value::from(if link.approximate {
                "approximate"
            } else {
                "exact"
            }),
        ),
        None => (
            "none linked: unknown",
            Value::Null,
            Value::Null,
            Value::Null,
        ),
    };
    let cells = vec![
        Value::from(entity.name()),
        Value::from(path.clone()),
        Value::from(found),
        test,
        hops,
        edges,
        seen.map_or(Value::Null, |s| Value::from(status_word(s))),
    ];
    Some(Row {
        rank: rank(link.is_some(), seen),
        path,
        name: entity.name().to_string(),
        cells,
    })
}

fn unsupported() -> PluginResult {
    PluginResult {
        state: AnalysisState::Unsupported,
        data: json!({
            "code": "no_test_code",
            "message": "No test code was recognised in this Model, so linked tests cannot be looked for. Absence of a link would mean nothing here.",
            "testRule": TEST_RULE,
        }),
    }
}

/// The report for `changed` entity keys over `model`, joined with the review marks when `review` is
/// present. `unsupported` when the path rule recognises no test code.
pub fn linked_tests_report(
    model: &Model,
    changed: &[String],
    review: Option<&ReviewState>,
) -> PluginResult {
    let walk = walk_from_tests(model);
    if walk.test_entities == 0 {
        return unsupported();
    }
    let status: HashMap<&str, ReviewStatus> = review
        .map(|review| {
            review
                .files
                .iter()
                .map(|file| (file.path.as_str(), file.status))
                .collect()
        })
        .unwrap_or_default();
    let mut rows: Vec<Row> = changed
        .iter()
        .filter_map(|key| row(model, &walk, key, &status, review.is_some()))
        .collect();
    rows.sort_by(|a, b| (a.rank, &a.path, &a.name).cmp(&(b.rank, &b.path, &b.name)));
    let total = rows.len();
    let linked = rows.iter().filter(|r| r.rank >= 2).count();
    let unseen_none = rows.iter().filter(|r| r.rank == 0).count();
    rows.truncate(MAX_LINKED_ROWS);
    let scope = format!(
        "{MAX_TEST_HOPS} hops forward from test code over calls and references; edges from name matching are labelled approximate; test code by path rule; no link means unknown, not untested"
    );
    PluginResult {
        state: AnalysisState::Ready,
        data: json!({
            "view": "table",
            "columns": COLUMNS,
            "rows": rows.iter().map(|r| &r.cells).collect::<Vec<_>>(),
            "scope": scope,
            "approximate": true,
            "testRule": TEST_RULE,
            "testEntities": walk.test_entities,
            "testFiles": walk.test_files,
            "shown": rows.len(),
            "total": total,
            "linkedFound": linked,
            "noneLinked": total - linked,
            "unviewedNoneLinked": if review.is_some() { Some(unseen_none) } else { None },
            "reviewed": review.is_some(),
        }),
    }
}
