use super::build::cell_id;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    pub id: String,
    pub label: String,
    pub order: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixCell {
    pub id: String,
    pub layer: String,
    pub domain: String,
    pub size: u32,
    #[serde(default)]
    pub symbol_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixEdge {
    pub from: String,
    pub to: String,
    #[serde(default = "default_weight")]
    pub weight: u32,
}

fn default_weight() -> u32 {
    1
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixStats {
    pub files: u32,
    pub symbols: u32,
    pub edges: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodeMatrix {
    pub generation: String,
    #[serde(default = "default_lens")]
    pub lens: String,
    pub layers: Vec<Layer>,
    pub domains: Vec<String>,
    pub cells: Vec<MatrixCell>,
    #[serde(default)]
    pub edges: Vec<MatrixEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<MatrixStats>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

pub(super) fn default_lens() -> String {
    "layer-domain".into()
}

/// A classification produced by a language provider or a Structure adapter.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CellAssignment {
    pub key: String,
    pub layer: String,
    pub domain: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixSpec {
    pub layers: Vec<Layer>,
    pub domains: Vec<String>,
    #[serde(default)]
    pub assignments: Vec<CellAssignment>,
}

/// Fast lookup from a symbol key to its cell id, after validation against the spec.
#[derive(Debug, Clone, Default)]
pub struct CellIndex {
    by_key: HashMap<String, String>,
}

impl CellIndex {
    pub fn from_spec(spec: &MatrixSpec) -> Self {
        let layers: HashSet<&str> = spec.layers.iter().map(|layer| layer.id.as_str()).collect();
        let domains: HashSet<&str> = spec.domains.iter().map(String::as_str).collect();
        let mut by_key = HashMap::with_capacity(spec.assignments.len());
        for assignment in &spec.assignments {
            if layers.contains(assignment.layer.as_str())
                && domains.contains(assignment.domain.as_str())
            {
                by_key.insert(
                    assignment.key.clone(),
                    cell_id(&assignment.layer, &assignment.domain),
                );
            }
        }
        Self { by_key }
    }

    pub fn cell_of(&self, key: &str) -> Option<&str> {
        self.by_key.get(key).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }
}
