use crate::matrix::{CellIndex, MatrixSpec};
use crate::model::{CodeGraph, CodeRelation};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImpactedCell {
    pub id: String,
    pub distance: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Impact {
    pub base: String,
    #[serde(default)]
    pub head: Option<String>,
    #[serde(default)]
    pub changed_files: Vec<String>,
    #[serde(default)]
    pub changed_symbols: Vec<String>,
    #[serde(default)]
    pub changed_cells: Vec<String>,
    #[serde(default)]
    pub impacted_cells: Vec<ImpactedCell>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImpactRequest {
    pub base: String,
    #[serde(default)]
    pub head: Option<String>,
    #[serde(default)]
    pub changed_files: Vec<String>,
    #[serde(default)]
    pub changed_symbols: Vec<String>,
    #[serde(default = "default_depth")]
    pub max_depth: u32,
}

fn default_depth() -> u32 {
    3
}

impl ImpactRequest {
    pub fn working_tree(base: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            head: None,
            changed_files: Vec::new(),
            changed_symbols: Vec::new(),
            max_depth: default_depth(),
        }
    }
}

/// Compute changed cells and their dependents. Edges are `from depends on to`, so changes propagate
/// backwards along incoming edges. The BFS is bounded to keep the result explainable.
pub fn analyze_impact(graph: &CodeGraph, spec: &MatrixSpec, request: &ImpactRequest) -> Impact {
    let index = CellIndex::from_spec(spec);
    let mut warnings = Vec::new();
    let mut changed_cells = HashSet::new();
    let mut changed_symbols = request.changed_symbols.clone();

    for key in &request.changed_symbols {
        match index.cell_of(key) {
            Some(cell) => {
                changed_cells.insert(cell.to_string());
            }
            None => warnings.push(format!("symbol `{key}` is not classified")),
        }
    }

    for file in &request.changed_files {
        let entities = graph.entities_in_file(file);
        if entities.is_empty() {
            warnings.push(format!("no indexed symbols for `{file}`"));
            continue;
        }
        for entity in entities {
            if let Some(cell) = index.cell_of(&entity.key) {
                changed_cells.insert(cell.to_string());
                changed_symbols.push(entity.key.clone());
            } else {
                warnings.push(format!("entity `{}` is not classified", entity.name));
            }
        }
    }

    changed_symbols.sort();
    changed_symbols.dedup();

    let reverse = reverse_cell_edges(graph, &index);
    let mut impacted: BTreeMap<String, u32> = BTreeMap::new();
    let mut queue: VecDeque<(String, u32)> = VecDeque::new();
    let mut initial_cells = changed_cells.iter().cloned().collect::<Vec<_>>();
    initial_cells.sort();
    for cell in initial_cells {
        queue.push_back((cell, 0));
    }

    let mut visited: HashSet<String> = changed_cells.iter().cloned().collect();
    while let Some((cell, distance)) = queue.pop_front() {
        if distance >= request.max_depth {
            continue;
        }
        let Some(dependents) = reverse.get(&cell) else {
            continue;
        };
        for dependent in dependents {
            if changed_cells.contains(dependent) {
                continue;
            }
            let next_distance = distance + 1;
            impacted
                .entry(dependent.clone())
                .and_modify(|current| *current = (*current).min(next_distance))
                .or_insert(next_distance);
            if visited.insert(dependent.clone()) {
                queue.push_back((dependent.clone(), next_distance));
            }
        }
    }

    let mut changed_cells = changed_cells.into_iter().collect::<Vec<_>>();
    changed_cells.sort();
    let impacted_cells = impacted
        .into_iter()
        .map(|(id, distance)| ImpactedCell { id, distance })
        .collect();

    Impact {
        base: request.base.clone(),
        head: request.head.clone(),
        changed_files: request.changed_files.clone(),
        changed_symbols,
        changed_cells,
        impacted_cells,
        warnings,
    }
}

fn reverse_cell_edges(graph: &CodeGraph, index: &CellIndex) -> BTreeMap<String, BTreeSet<String>> {
    let mut reverse: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for relation in &graph.relations {
        register_reverse(index, relation, &mut reverse);
    }
    reverse
}

fn register_reverse(
    index: &CellIndex,
    relation: &CodeRelation,
    reverse: &mut BTreeMap<String, BTreeSet<String>>,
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
    reverse
        .entry(to.to_string())
        .or_default()
        .insert(from.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix::{CellAssignment, Layer};
    use crate::model::{CodeEntity, EntityKind, RelationKind};

    fn fixture() -> (CodeGraph, MatrixSpec) {
        let graph = CodeGraph::new(
            vec![
                CodeEntity::local("store", EntityKind::Class, "TagStore"),
                CodeEntity::local("service", EntityKind::Class, "TagService"),
                CodeEntity::local("server", EntityKind::Class, "WorkspaceServer"),
                CodeEntity::local("ui", EntityKind::Class, "Shell"),
            ],
            vec![
                CodeRelation::new("service", "store", RelationKind::Calls),
                CodeRelation::new("server", "service", RelationKind::Calls),
                CodeRelation::new("ui", "server", RelationKind::Calls),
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
                    key: "ui".into(),
                    layer: "entry".into(),
                    domain: "workspace".into(),
                },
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
    fn propagates_from_persistence_to_business_and_entry() {
        let (graph, spec) = fixture();
        let mut request = ImpactRequest::working_tree("main");
        request.changed_symbols.push("store".into());
        let impact = analyze_impact(&graph, &spec, &request);
        assert_eq!(impact.changed_cells, vec!["persistence:tags"]);
        assert_eq!(
            impact.impacted_cells,
            vec![
                ImpactedCell {
                    id: "business:tags".into(),
                    distance: 1
                },
                ImpactedCell {
                    id: "entry:workspace".into(),
                    distance: 2
                },
            ]
        );
    }

    #[test]
    fn reports_unclassified_symbols() {
        let (graph, spec) = fixture();
        let mut request = ImpactRequest::working_tree("main");
        request.changed_symbols.push("missing".into());
        let impact = analyze_impact(&graph, &spec, &request);
        assert!(impact.warnings.iter().any(|w| w.contains("missing")));
    }

    #[test]
    fn respects_max_depth() {
        let (graph, spec) = fixture();
        let mut request = ImpactRequest::working_tree("main");
        request.changed_symbols.push("store".into());
        request.max_depth = 1;
        let impact = analyze_impact(&graph, &spec, &request);
        assert_eq!(impact.impacted_cells.len(), 1);
        assert_eq!(impact.impacted_cells[0].id, "business:tags");
    }

    #[test]
    fn no_changes_means_no_impact() {
        let (graph, spec) = fixture();
        let impact = analyze_impact(&graph, &spec, &ImpactRequest::working_tree("main"));
        assert!(impact.changed_cells.is_empty());
        assert!(impact.impacted_cells.is_empty());
        assert!(impact.changed_symbols.is_empty());
    }

    #[test]
    fn serializes_missing_head_as_null() {
        let (graph, spec) = fixture();
        let impact = analyze_impact(&graph, &spec, &ImpactRequest::working_tree("main"));
        let json = serde_json::to_string(&impact).expect("serialize");
        assert!(json.contains("\"head\":null"), "{json}");
    }
}
