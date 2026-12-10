//! Structure as an analysis plugin over the project's `Model` (ADR-0063 R3).
//!
//! One [`StructureAnalysis`] per Model generation: the classification, the matrix with its members and
//! the view graph, computed in-process from the same `Model` `ModelIndex` built. The impact of a
//! change set is computed on demand from the retained classification.

use std::time::Instant;

use fluid_core::{
    PluginHost, PluginKind, PluginManifest, PluginPermission, PluginRuntime, StructureGraph,
    StructureGraphResponse, StructureHeader, StructureImpactResponse, StructureMatrix,
    StructureMatrixResponse, StructureProblem, StructureState,
};
use structure_model::{Classification, GraphOptions, Lens, classify, graph, matrix};

use crate::{
    ModelIndex, structure_impact,
    structure_rules::{Resolved, problem, resolve, state_of},
    structure_wire::{self, MAX_GRAPH_EDGES, MAX_GRAPH_NODES},
};

/// Id of the built-in Structure plugin.
pub const STRUCTURE_PLUGIN_ID: &str = "structure";

/// The built-in manifest, registered through the plugin registry like any other plugin so the UI can
/// bind review tabs to the `matrix`, `graph` and `impact` capabilities.
pub fn structure_plugin_manifest() -> PluginManifest {
    PluginManifest {
        id: STRUCTURE_PLUGIN_ID.into(),
        label: "Structure".into(),
        kind: PluginKind::Analysis,
        version: "0.6.0".into(),
        capabilities: vec!["matrix".into(), "graph".into(), "impact".into()],
        config: None,
        runtime: PluginRuntime::Native,
        host: PluginHost::Server,
        entry: "structure-model".into(),
        permissions: vec![PluginPermission::WorkspaceRead],
        slots: vec!["review.tab".into()],
        contract_version: fluid_core::CURRENT_CONTRACT_VERSION,
        consumes: Vec::new(),
        inspect: Some(fluid_core::InspectCapability {
            sections: vec![fluid_core::InspectSectionDecl {
                id: "placement".into(),
                title: "Placement".into(),
                kinds: None,
            }],
        }),
    }
}

struct Computed {
    classification: Classification,
    matrix: StructureMatrix,
    graph: StructureGraph,
}

/// The Structure result for one Model generation, or the typed reason there is none.
pub struct StructureAnalysis {
    header: StructureHeader,
    computed: Option<Computed>,
}

/// The header of an answer that carries no result yet.
pub fn header(
    state: StructureState,
    generation: &str,
    model_languages: Vec<String>,
    problem: Option<StructureProblem>,
) -> StructureHeader {
    StructureHeader {
        state,
        generation: generation.to_string(),
        model_languages,
        rules_source: None,
        problem,
    }
}

impl StructureAnalysis {
    /// Classifies `index`'s Model and builds the matrix and graph. `show_all_nodes` lifts the graph's
    /// node and edge caps (the project's show-all setting). Never fails: a refusal becomes the
    /// `unsupported` or `failed` state of the answer. Blocking and CPU-bound.
    pub fn compute(index: &ModelIndex, generation: &str, show_all_nodes: bool) -> Self {
        let status = index.status(generation, None);
        let base = header(
            StructureState::Ready,
            generation,
            status.languages.clone(),
            None,
        );
        let refused = |problem: StructureProblem| Self {
            header: StructureHeader {
                state: state_of(&problem),
                problem: Some(problem),
                ..base.clone()
            },
            computed: None,
        };
        let resolved = match resolve(index.root(), index.model()) {
            Ok(resolved) => resolved,
            Err(problem) => return refused(problem),
        };
        match run(index, &resolved, show_all_nodes) {
            Ok(computed) => Self {
                header: StructureHeader {
                    rules_source: Some(resolved.source),
                    ..base
                },
                computed: Some(computed),
            },
            Err(error) => {
                tracing::warn!(code = error.code(), %error, "structure analysis failed");
                refused(problem(&error))
            }
        }
    }

    pub fn header(&self) -> &StructureHeader {
        &self.header
    }

    /// The matrix cells, borrowed; empty when there is no result.
    pub fn cells(&self) -> &[fluid_core::StructureCell] {
        self.computed
            .as_ref()
            .map_or(&[], |computed| computed.matrix.cells.as_slice())
    }

    /// Structure's layers in order, borrowed; empty when there is no result.
    pub fn layers(&self) -> &[fluid_core::StructureLayer] {
        self.computed
            .as_ref()
            .map_or(&[], |computed| computed.matrix.layers.as_slice())
    }

    pub fn matrix_response(&self) -> StructureMatrixResponse {
        StructureMatrixResponse {
            header: self.header.clone(),
            matrix: self.computed.as_ref().map(|c| c.matrix.clone()),
        }
    }

    pub fn graph_response(&self) -> StructureGraphResponse {
        StructureGraphResponse {
            header: self.header.clone(),
            graph: self.computed.as_ref().map(|c| c.graph.clone()),
        }
    }

    /// The impact of the change set `base..working tree` (`HEAD` when `base` is `None`). Without a
    /// result to project onto, the answer carries the header only.
    pub fn impact_response(
        &self,
        index: &ModelIndex,
        base: Option<&str>,
    ) -> StructureImpactResponse {
        self.impact_response_capped(index, base, structure_impact::MAX_REACHED)
    }

    /// `impact_response` listing at most `max_reached` reached entities.
    pub(crate) fn impact_response_capped(
        &self,
        index: &ModelIndex,
        base: Option<&str>,
        max_reached: usize,
    ) -> StructureImpactResponse {
        let Some(computed) = &self.computed else {
            return StructureImpactResponse {
                header: self.header.clone(),
                impact: None,
            };
        };
        let run = structure_impact::run(
            index.workspace(),
            index.model(),
            index.root(),
            &computed.classification,
            base,
            max_reached,
        );
        match run {
            Ok(impact) => StructureImpactResponse {
                header: self.header.clone(),
                impact: Some(impact),
            },
            Err(error) => {
                tracing::warn!(code = error.code(), %error, "structure impact failed");
                StructureImpactResponse {
                    header: StructureHeader {
                        state: StructureState::Failed,
                        problem: Some(problem(&error)),
                        ..self.header.clone()
                    },
                    impact: None,
                }
            }
        }
    }
}

/// The graph caps for a mode: the defaults, or none at all when every node and edge is wanted.
pub fn graph_options(show_all_nodes: bool) -> GraphOptions {
    if show_all_nodes {
        GraphOptions {
            max_nodes: None,
            max_edges: None,
        }
    } else {
        GraphOptions {
            max_nodes: Some(MAX_GRAPH_NODES),
            max_edges: Some(MAX_GRAPH_EDGES),
        }
    }
}

fn run(
    index: &ModelIndex,
    resolved: &Resolved,
    show_all_nodes: bool,
) -> Result<Computed, structure_model::StructureError> {
    let started = Instant::now();
    let model = index.model();
    let classification = classify(model, &resolved.rules, Lens::LayerDomain)?;
    let matrix_view = matrix(model, &classification)?;
    let graph_view = graph(model, &classification, &graph_options(show_all_nodes))?;
    tracing::info!(
        languages = matrix_view.languages.len(),
        cells = matrix_view.cells.len(),
        nodes = graph_view.total_nodes,
        ms = started.elapsed().as_millis() as u64,
        "structure analysed"
    );
    Ok(Computed {
        matrix: structure_wire::matrix(&matrix_view),
        graph: structure_wire::graph(&graph_view, show_all_nodes),
        classification,
    })
}
