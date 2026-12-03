//! The matrix emitted by `structure analyze` (ADR-0061).
//!
//! Structure owns the layer × domain classification. These structs are the smallest faithful mirror
//! of its JSON that the bridge needs, and [`StructureMatrix::validate`] checks the cross-references
//! before a caller can use a cell or an edge. Unknown fields are ignored on purpose: a later
//! Structure release may add data without breaking this reader.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureMatrix {
    pub project: String,
    pub language: String,
    #[serde(default)]
    pub projects: Vec<StructureProject>,
    pub layers: Vec<StructureLayer>,
    pub domains: Vec<String>,
    pub cells: Vec<StructureCell>,
    pub edges: Vec<StructureEdgeGroup>,
    #[serde(default)]
    pub http_edges: Vec<StructureEdgeGroup>,
    #[serde(default)]
    pub rpc_edges: Vec<StructureEdgeGroup>,
    pub stats: StructureStats,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub domain_tree: Vec<StructureDomainNode>,
}

/// One analysed root of a multi-root matrix.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureProject {
    pub name: String,
    pub root: String,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureLayer {
    pub id: String,
    pub label: String,
    pub order: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureCell {
    pub id: String,
    pub layer: String,
    pub domain: String,
    pub size: u64,
}

/// Directed edges from one cell; indices refer to [`StructureMatrix::cells`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureEdgeGroup {
    pub from: usize,
    /// `[target index, weight]`, sorted by target index.
    pub targets: Vec<(usize, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureStats {
    pub files: u64,
    pub symbols: u64,
    pub edges: u64,
    pub elapsed_ms: u64,
}

/// A node of the module tree; only leaves carry a matrix `domain`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct StructureDomainNode {
    pub label: String,
    #[serde(default)]
    pub domain: Option<String>,
    pub size: u64,
    #[serde(default)]
    pub children: Vec<StructureDomainNode>,
}

impl StructureMatrix {
    /// Reject a matrix whose cells or edges cannot be read back.
    ///
    /// The CLI always emits `layer:domain` cell ids; a duplicate layer, a duplicate domain, a cell
    /// pointing at an unknown row/column, or an edge index outside `cells` means the JSON is not the
    /// shape this bridge was written for.
    pub fn validate(&self) -> Result<(), String> {
        if self.layers.is_empty() {
            return Err("`layers` is empty".into());
        }
        if self.domains.is_empty() {
            return Err("`domains` is empty".into());
        }
        let mut layer_ids = BTreeSet::new();
        for layer in &self.layers {
            if layer.id.trim().is_empty() {
                return Err("a layer has an empty id".into());
            }
            if !layer_ids.insert(layer.id.as_str()) {
                return Err(format!("layer id `{}` is duplicated", layer.id));
            }
        }
        let mut domain_names = BTreeSet::new();
        for domain in &self.domains {
            if domain.trim().is_empty() {
                return Err("a domain is empty".into());
            }
            if !domain_names.insert(domain.as_str()) {
                return Err(format!("domain `{domain}` is duplicated"));
            }
        }
        for cell in &self.cells {
            if !layer_ids.contains(cell.layer.as_str()) {
                return Err(format!(
                    "cell `{}` uses unknown layer `{}`",
                    cell.id, cell.layer
                ));
            }
            if !domain_names.contains(cell.domain.as_str()) {
                return Err(format!(
                    "cell `{}` uses unknown domain `{}`",
                    cell.id, cell.domain
                ));
            }
            let expected = format!("{}:{}", cell.layer, cell.domain);
            if cell.id != expected {
                return Err(format!("cell id `{}` does not match `{expected}`", cell.id));
            }
            if cell.size == 0 {
                return Err(format!("cell `{}` has an empty size", cell.id));
            }
        }
        for group in self
            .edges
            .iter()
            .chain(&self.http_edges)
            .chain(&self.rpc_edges)
        {
            if group.from >= self.cells.len() {
                return Err(format!(
                    "edge source {} is outside {} cells",
                    group.from,
                    self.cells.len()
                ));
            }
            for (target, weight) in &group.targets {
                if *target >= self.cells.len() {
                    return Err(format!(
                        "edge target {target} is outside {} cells",
                        self.cells.len()
                    ));
                }
                if *weight == 0 {
                    return Err(format!("edge {} -> {target} has a zero weight", group.from));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "project":"sample",
        "language":"java",
        "layers":[{"id":"business","label":"Business","order":1}],
        "domains":["account"],
        "cells":[{"id":"business:account","layer":"business","domain":"account","size":2}],
        "edges":[{"from":0,"targets":[[0,3]]}],
        "stats":{"files":1,"symbols":2,"edges":3,"elapsed_ms":4}
    }"#;

    fn parsed() -> StructureMatrix {
        serde_json::from_str(SAMPLE).expect("sample matrix")
    }

    #[test]
    fn accepts_the_structure_matrix_shape_and_ignores_additive_fields() {
        let matrix = parsed();
        matrix.validate().expect("valid matrix");
        assert_eq!(matrix.cells[0].id, "business:account");
        assert_eq!(matrix.edges[0].targets, vec![(0, 3)]);

        let with_extra: StructureMatrix = serde_json::from_str(
            r#"{"project":"p","language":"java","layers":[],"domains":[],
                "cells":[],"edges":[],"stats":{"files":0,"symbols":0,"edges":0,"elapsed_ms":0},
                "future_field":true}"#,
        )
        .expect("unknown fields are ignored");
        assert!(with_extra.validate().is_err(), "empty layers are rejected");
    }

    #[test]
    fn rejects_broken_cross_references() {
        let mut matrix = parsed();
        matrix.cells[0].layer = "missing".into();
        assert!(matrix.validate().unwrap_err().contains("unknown layer"));

        let mut matrix = parsed();
        matrix.cells[0].id = "wrong".into();
        assert!(matrix.validate().unwrap_err().contains("does not match"));

        let mut matrix = parsed();
        matrix.edges[0].targets = vec![(4, 1)];
        assert!(matrix.validate().unwrap_err().contains("outside"));

        let mut matrix = parsed();
        matrix.domains.push("account".into());
        assert!(matrix.validate().unwrap_err().contains("duplicated"));
    }
}
