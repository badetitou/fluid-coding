//! Pure projection of the cached Model analysis and cell impact into the Home card. No I/O and no
//! graph recomputation: the server already computed both facts once per index generation.

use fluid_core::ImpactedCell;
use fluid_index::ModelAnalysis;

use super::now_types::{HealthCycle, ModelHealth, Queue};

/// Rows shown before the card's "+N more" line. Counts always describe the full result.
pub(crate) const HEALTH_ITEMS: usize = 5;

pub(crate) fn model_health(
    generation: &str,
    analysis: &ModelAnalysis,
    impacted: &[ImpactedCell],
) -> ModelHealth {
    ModelHealth {
        generation: generation.to_string(),
        cycles: Queue::capped(
            analysis
                .cycles
                .iter()
                .map(|members| HealthCycle {
                    entities: members.clone(),
                })
                .collect(),
            HEALTH_ITEMS,
        ),
        cyclic_entities: analysis.cyclic_entities,
        self_calls: analysis.self_call_count,
        impacted_cells: Queue::capped(impacted.to_vec(), HEALTH_ITEMS),
        warnings: Queue::capped(analysis.warnings.clone(), HEALTH_ITEMS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn analysis() -> ModelAnalysis {
        serde_json::from_str(include_str!(
            "../../../../fixtures/contracts/model-analysis.json"
        ))
        .expect("shared analysis fixture")
    }

    #[test]
    fn projects_the_shared_fixture_without_touching_degrees_or_propagation() {
        let cells = [
            ImpactedCell {
                id: "crates:index".to_string(),
                distance: 1,
            },
            ImpactedCell {
                id: "apps:web".to_string(),
                distance: 2,
            },
        ];
        let health = model_health("real:fixture", &analysis(), &cells);
        assert_eq!(health.generation, "real:fixture");
        assert_eq!(health.cycles.count, 1);
        assert_eq!(health.cycles.items[0].entities.len(), 2);
        assert_eq!(health.cyclic_entities, 2);
        assert_eq!(health.self_calls, 1);
        assert_eq!(health.impacted_cells.count, 2);
        assert_eq!(health.impacted_cells.items[1].id, "apps:web");
        assert_eq!(health.warnings.count, 0);
        let json = serde_json::to_value(&health).expect("json");
        assert!(json.get("degrees").is_none());
        assert!(json.get("propagation").is_none());
    }

    #[test]
    fn caps_rows_but_keeps_the_full_counts() {
        let mut base = analysis();
        base.cycles = (0..8)
            .map(|n| vec![format!("a{n}"), format!("b{n}")])
            .collect();
        base.warnings = (0..7).map(|n| format!("analysis warning {n}")).collect();
        let cells: Vec<ImpactedCell> = (0..9)
            .map(|n| ImpactedCell {
                id: format!("layer:{n}"),
                distance: 1,
            })
            .collect();
        let health = model_health("gen", &base, &cells);
        assert_eq!(health.cycles.count, 8);
        assert_eq!(health.cycles.items.len(), HEALTH_ITEMS);
        assert_eq!(health.impacted_cells.count, 9);
        assert_eq!(health.impacted_cells.items.len(), HEALTH_ITEMS);
        assert_eq!(health.warnings.count, 7);
        assert_eq!(health.warnings.items.len(), HEALTH_ITEMS);
    }

    #[test]
    fn surfaces_engine_warnings_as_data() {
        let mut base = analysis();
        base.warnings = vec!["propagation: upstream failed".to_string()];
        let health = model_health("gen", &base, &[]);
        assert_eq!(
            serde_json::to_value(health.warnings).expect("json"),
            json!({ "count": 1, "items": ["propagation: upstream failed"] })
        );
    }
}
