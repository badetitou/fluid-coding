//! `model-analysis` results mapped to the wire types of `fluid-core` (ADR-0063 R2).

use fluid_core::{ModelAnalysis, ModelCycles, ModelDegreeRow, ModelEntityRef, ModelUnused};
use model_factory::{
    EntityRef,
    analysis::{self, Cycle, Degree, Degrees, Unused},
    core::EntityId,
};

use crate::model_index::{ModelError, ModelIndex, clamp};

/// Rows in `topDegrees`.
pub const TOP_DEGREES: usize = 20;
/// Cyclic components listed, largest first.
pub const MAX_CYCLES: usize = 20;
/// Members listed per cyclic component.
pub const MAX_CYCLE_MEMBERS: usize = 20;
/// Unused entities listed; `total` always counts all of them.
pub const MAX_UNUSED: usize = 200;

impl ModelIndex {
    /// Cycles, top degrees and unused entities of the current Model, tagged with `generation`.
    pub fn analyze(&self, generation: &str) -> Result<ModelAnalysis, ModelError> {
        let model = self.model();
        fn failed<E: std::fmt::Display>(error: E) -> ModelError {
            ModelError::AnalysisFailed {
                message: format!("{error:#}"),
            }
        }
        let cycles = analysis::run(&Cycle::default(), model).map_err(failed)?;
        let degrees = analysis::run(&Degree::default(), model).map_err(failed)?;
        let unused = analysis::run(&Unused::default(), model).map_err(failed)?;

        let entity = |id: EntityId| model.entity(id).map(entity_ref);
        let mut components: Vec<&Vec<EntityId>> = cycles.components.iter().collect();
        components.sort_by_key(|component| std::cmp::Reverse(component.len()));
        let components = components
            .into_iter()
            .take(MAX_CYCLES)
            .map(|component| {
                component
                    .iter()
                    .take(MAX_CYCLE_MEMBERS)
                    .filter_map(|id| entity(*id))
                    .collect()
            })
            .collect();
        let top_degrees = degrees
            .ranked()
            .into_iter()
            .take(TOP_DEGREES)
            .filter_map(|(id, _)| degree_row(&degrees, id, entity(id)?))
            .collect();
        let items = unused
            .iter()
            .take(MAX_UNUSED)
            .filter_map(|id| entity(*id))
            .collect();
        Ok(ModelAnalysis {
            generation: generation.to_string(),
            entities: clamp(model.entity_count()),
            relations: clamp(model.relation_count()),
            cycles: ModelCycles {
                count: clamp(cycles.components.len()),
                cyclic_entities: clamp(cycles.cyclic_entities),
                self_loop_count: clamp(cycles.self_loops.len()),
                components,
            },
            top_degrees,
            unused: ModelUnused {
                total: clamp(unused.len()),
                items,
            },
        })
    }
}

fn degree_row(degrees: &Degrees, id: EntityId, entity: ModelEntityRef) -> Option<ModelDegreeRow> {
    Some(ModelDegreeRow {
        entity,
        incoming: clamp(degrees.in_degree(id)),
        outgoing: clamp(degrees.out_degree(id)),
    })
}

fn entity_ref(entity: EntityRef<'_>) -> ModelEntityRef {
    ModelEntityRef {
        key: entity.key().to_string(),
        name: entity.name().to_string(),
        kind: entity.kind_name().to_string(),
        file: entity.file().map(str::to_string),
    }
}
