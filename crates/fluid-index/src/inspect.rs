//! Entity facts for `/api/inspect` (ADR-0067): the header and the built-in `model` and `structure`
//! sections, read from the Model and the Structure result. No classifier and no graph algorithm here.

use fluid_core::InspectHeader;
use model_factory::core::RelationKind;
use serde_json::{Value, json};

use crate::{ModelIndex, StructureAnalysis};

/// Rows listed per direction; `total` counts all of them (ADR-0066).
pub const MAX_EDGE_ROWS: usize = 25;

impl ModelIndex {
    /// The header of the entity `key`, or `None` when the Model has no such key.
    pub fn inspect_header(&self, key: &str) -> Option<InspectHeader> {
        let entity = self.model().by_key(key)?;
        let mut container: Vec<String> = entity
            .ancestors()
            .map(|parent| parent.name().to_string())
            .collect();
        container.reverse();
        Some(InspectHeader {
            key: entity.key().to_string(),
            name: entity.name().to_string(),
            kind: entity.kind_name().to_string(),
            container,
            file: entity.file().map(str::to_string),
            line: entity
                .range()
                .map(|range| range.start_line.saturating_add(1)),
        })
    }

    /// Callers and callees of `key` as a `table`, each direction capped with `shown` and `total`.
    pub fn inspect_edges(&self, key: &str) -> Option<Value> {
        let entity = self.model().by_key(key)?;
        let callers = entity
            .incoming()
            .filter(|relation| *relation.kind() == RelationKind::Calls)
            .map(|relation| relation.from());
        let callees = entity
            .outgoing()
            .filter(|relation| *relation.kind() == RelationKind::Calls)
            .map(|relation| relation.to());
        let (mut rows, mut total) = (Vec::new(), 0usize);
        for (label, side) in [
            ("caller", callers.collect::<Vec<_>>()),
            ("callee", callees.collect()),
        ] {
            total += side.len();
            for other in side.into_iter().take(MAX_EDGE_ROWS) {
                rows.push(json!([
                    label,
                    other.name(),
                    other.kind_name(),
                    other.file()
                ]));
            }
        }
        Some(json!({
            "view": "table",
            "columns": ["Direction", "Entity", "Kind", "File"],
            "rows": rows,
            "shown": rows.len(),
            "total": total,
            "scope": "direct calls only",
        }))
    }
}

impl StructureAnalysis {
    /// Layer, domain and cell of `key` as `metrics`; `None` when Structure placed no cell on it
    /// (containers, for example).
    pub fn inspect_placement(&self, key: &str) -> Option<Value> {
        let cell = self
            .cells()
            .iter()
            .find(|cell| cell.members.iter().any(|member| member == key))?;
        let layer = self
            .layers()
            .iter()
            .find(|layer| layer.id == cell.layer)
            .map_or(cell.layer.as_str(), |layer| layer.label.as_str());
        Some(json!({
            "view": "metrics",
            "items": [
                { "label": "Layer", "value": layer },
                { "label": "Domain", "value": cell.domain },
                { "label": "Cell", "value": cell.id },
                { "label": "Cell size", "value": cell.size },
            ],
        }))
    }
}
