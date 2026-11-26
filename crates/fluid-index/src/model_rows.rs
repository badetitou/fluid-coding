//! Degree ranking and unused-entity rows for the analysis endpoint. Computed by `model-analysis`;
//! this module only turns ids into serializable rows and drops tests and build scripts.

use std::collections::HashSet;

use fluid_core::CodeGraph;
use model_analysis::{Analysis, Degree, Unused};
use model_core::Model;
use serde::{Deserialize, Serialize};

pub const MAX_DEGREE_ROWS: usize = 50;
pub const MAX_UNUSED_ROWS: usize = 200;

/// One entity with its fan-in and fan-out over every relation kind.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DegreeRow {
    pub key: String,
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub incoming: usize,
    pub outgoing: usize,
    pub total: usize,
}

/// An isolated source entity: no incoming and no outgoing Calls/References/Implements edge.
/// A lead for dead code, not proof (call edges are name-resolved).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UnusedRow {
    pub key: String,
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

fn non_source_keys(graph: &CodeGraph) -> HashSet<&str> {
    graph
        .entities
        .iter()
        .filter(|entity| !entity.role.is_source())
        .map(|entity| entity.key.as_str())
        .collect()
}

pub(crate) fn degree_rows(
    model: &Model,
    graph: &CodeGraph,
    warnings: &mut Vec<String>,
) -> Vec<DegreeRow> {
    let degrees = match Degree::default().run(model) {
        Ok(degrees) => degrees,
        Err(error) => {
            warnings.push(format!("degrees: {error}"));
            return Vec::new();
        }
    };
    let skipped = non_source_keys(graph);
    degrees
        .ranked()
        .into_iter()
        .filter_map(|(id, total)| {
            let entity = model.entity(id)?;
            (!skipped.contains(entity.key())).then(|| DegreeRow {
                key: entity.key().to_string(),
                name: entity.name().to_string(),
                kind: entity.kind_name().to_string(),
                file: entity.file().map(str::to_string),
                incoming: degrees.in_degree(id),
                outgoing: degrees.out_degree(id),
                total,
            })
        })
        .take(MAX_DEGREE_ROWS)
        .collect()
}

pub(crate) fn unused_rows(
    model: &Model,
    graph: &CodeGraph,
    warnings: &mut Vec<String>,
) -> (Vec<UnusedRow>, usize) {
    let ids = match Unused::default().run(model) {
        Ok(ids) => ids,
        Err(error) => {
            warnings.push(format!("unused: {error}"));
            return (Vec::new(), 0);
        }
    };
    let skipped = non_source_keys(graph);
    let mut rows: Vec<UnusedRow> = ids
        .into_iter()
        .filter_map(|id| model.entity(id))
        .filter(|entity| !skipped.contains(entity.key()))
        .map(|entity| UnusedRow {
            key: entity.key().to_string(),
            name: entity.name().to_string(),
            kind: entity.kind_name().to_string(),
            file: entity.file().map(str::to_string),
        })
        .collect();
    rows.sort_by(|left, right| left.key.cmp(&right.key));
    let count = rows.len();
    rows.truncate(MAX_UNUSED_ROWS);
    (rows, count)
}
