use crate::model::{CodeGraph, CodeRelation};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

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

fn default_lens() -> String {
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

pub fn cell_id(layer: &str, domain: &str) -> String {
    format!("{layer}:{domain}")
}

/// Build the layer × domain quotient and its weighted edges. Pure and deterministic.
pub fn build_matrix(graph: &CodeGraph, spec: &MatrixSpec, generation: &str) -> CodeMatrix {
    let layers: HashSet<&str> = spec.layers.iter().map(|layer| layer.id.as_str()).collect();
    let domains: HashSet<&str> = spec.domains.iter().map(String::as_str).collect();
    let index = CellIndex::from_spec(spec);

    let mut symbols: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut unassigned = 0usize;
    for entity in &graph.entities {
        let Some(cell) = index.cell_of(&entity.key) else {
            unassigned += 1;
            continue;
        };
        let (layer, domain) = split_cell(cell);
        symbols
            .entry((layer.to_string(), domain.to_string()))
            .or_default()
            .push(entity.key.clone());
    }

    let mut edges: BTreeMap<(String, String), u32> = BTreeMap::new();
    for relation in &graph.relations {
        add_edge(&index, relation, &mut edges);
    }

    let mut cells = Vec::with_capacity(spec.layers.len() * spec.domains.len());
    for layer in &spec.layers {
        for domain in &spec.domains {
            let mut keys = symbols
                .get(&(layer.id.clone(), domain.clone()))
                .cloned()
                .unwrap_or_default();
            keys.sort();
            cells.push(MatrixCell {
                id: cell_id(&layer.id, domain),
                layer: layer.id.clone(),
                domain: domain.clone(),
                size: keys.len() as u32,
                symbol_keys: keys,
            });
        }
    }

    let mut warnings = Vec::new();
    if unassigned > 0 {
        warnings.push(format!("{unassigned} entities are not classified"));
    }
    let invalid_assignments = spec
        .assignments
        .iter()
        .filter(|assignment| {
            !layers.contains(assignment.layer.as_str())
                || !domains.contains(assignment.domain.as_str())
        })
        .count();
    if invalid_assignments > 0 {
        warnings.push(format!(
            "{invalid_assignments} assignments reference an unknown layer or domain"
        ));
    }

    let edges = edges
        .into_iter()
        .map(|((from, to), weight)| MatrixEdge { from, to, weight })
        .collect::<Vec<_>>();

    CodeMatrix {
        generation: generation.to_string(),
        lens: default_lens(),
        layers: spec.layers.clone(),
        domains: spec.domains.clone(),
        cells,
        stats: Some(MatrixStats {
            files: graph.files().len() as u32,
            symbols: graph.entities.len() as u32,
            edges: edges.len() as u32,
            elapsed_ms: None,
        }),
        edges,
        warnings,
    }
}

fn add_edge(
    index: &CellIndex,
    relation: &CodeRelation,
    edges: &mut BTreeMap<(String, String), u32>,
) {
    let Some(from) = index.cell_of(&relation.from) else {
        return;
    };
    let Some(to) = index.cell_of(&relation.to) else {
        return;
    };
    if from == to {
        return;
    }
    *edges.entry((from.to_string(), to.to_string())).or_insert(0) += relation.weight.max(1);
}

fn split_cell(cell: &str) -> (&str, &str) {
    cell.split_once(':').unwrap_or((cell, ""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CodeEntity, EntityKind, RelationKind};

    fn fixture() -> (CodeGraph, MatrixSpec) {
        let graph = CodeGraph::new(
            vec![
                CodeEntity::local("store", EntityKind::Class, "TagStore"),
                CodeEntity::local("service", EntityKind::Class, "TagService"),
                CodeEntity::local("server", EntityKind::Class, "WorkspaceServer"),
                CodeEntity::local("orphan", EntityKind::Class, "Unclassified"),
            ],
            vec![
                CodeRelation::new("service", "store", RelationKind::Calls),
                CodeRelation::new("server", "service", RelationKind::Calls),
                CodeRelation::new("service", "store", RelationKind::Calls),
            ],
        );
        let spec = MatrixSpec {
            layers: vec![
                Layer {
                    id: "entry".into(),
                    label: "entry".into(),
                    order: 0,
                },
                Layer {
                    id: "business".into(),
                    label: "business".into(),
                    order: 1,
                },
                Layer {
                    id: "persistence".into(),
                    label: "persistence".into(),
                    order: 2,
                },
            ],
            domains: vec!["workspace".into(), "tags".into()],
            assignments: vec![
                CellAssignment {
                    key: "server".into(),
                    layer: "entry".into(),
                    domain: "workspace".into(),
                },
                CellAssignment {
                    key: "service".into(),
                    layer: "business".into(),
                    domain: "tags".into(),
                },
                CellAssignment {
                    key: "store".into(),
                    layer: "persistence".into(),
                    domain: "tags".into(),
                },
            ],
        };
        (graph, spec)
    }

    #[test]
    fn builds_cells_with_symbols_and_weighted_edges() {
        let (graph, spec) = fixture();
        let matrix = build_matrix(&graph, &spec, "g1");

        assert_eq!(matrix.cells.len(), 6);
        let business_tags = matrix
            .cells
            .iter()
            .find(|cell| cell.id == "business:tags")
            .expect("cell");
        assert_eq!(business_tags.size, 1);
        assert_eq!(business_tags.symbol_keys, vec!["service"]);

        let edge = matrix
            .edges
            .iter()
            .find(|edge| edge.from == "business:tags" && edge.to == "persistence:tags")
            .expect("edge");
        assert_eq!(edge.weight, 2);
        assert_eq!(matrix.stats.as_ref().map(|stats| stats.symbols), Some(4));
        assert!(matrix.warnings.iter().any(|w| w.contains("not classified")));
    }

    #[test]
    fn ignores_edges_inside_a_cell() {
        let (graph, spec) = fixture();
        let mut graph = graph;
        graph
            .relations
            .push(CodeRelation::new("service", "service", RelationKind::Calls));
        let matrix = build_matrix(&graph, &spec, "g1");
        assert!(
            matrix
                .edges
                .iter()
                .all(|edge| edge.from != "business:tags" || edge.to != "business:tags")
        );
    }
}
