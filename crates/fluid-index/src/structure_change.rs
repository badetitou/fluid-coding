//! The change set Change Shape and the review roll-ups group: the changed entities of an impact placed
//! in their Structure cell and file. Blocking, reads the Model.

use std::collections::HashMap;

use fluid_core::{ReviewedEntity, StructureImpact, StructureLayer};

/// Layer and cell of the changed entities Structure could not place.
const UNPLACED: &str = "unplaced";

use crate::{ModelIndex, StructureAnalysis};

/// Placed changed entities with their cell and file, the delete-only files and Structure's layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSet {
    pub entities: Vec<ReviewedEntity>,
    pub deleted_files: Vec<String>,
    /// Size of the whole change, deleted-only files included.
    pub changed_files: u32,
    pub layers: Vec<StructureLayer>,
}

impl StructureAnalysis {
    /// Puts each changed key of `impact` in its cell and file (relative to the Model root). With
    /// `with_unplaced`, keys Structure could not place go in the `unplaced` cell instead of being left
    /// out. A changed file holding no placed entity is in no cell: its share is `changed_files` minus
    /// the files of the cells and `deleted_files`, which Change Shape reports as `unplacedFiles`.
    pub fn change_set(
        &self,
        index: &ModelIndex,
        impact: StructureImpact,
        with_unplaced: bool,
    ) -> ChangeSet {
        let mut owner = HashMap::new();
        for cell in self.cells() {
            for member in &cell.members {
                owner.insert(member.as_str(), (cell.layer.as_str(), cell.domain.as_str()));
            }
        }
        let path_of = |key: &str| Some(index.model().by_key(key)?.file()?.to_string());
        let mut entities: Vec<ReviewedEntity> = impact
            .changed_entities
            .iter()
            .filter_map(|key| {
                let (layer, cell) = owner.get(key.as_str())?;
                Some(ReviewedEntity {
                    layer: layer.to_string(),
                    cell: cell.to_string(),
                    path: path_of(key)?,
                })
            })
            .collect();
        if with_unplaced {
            entities.extend(impact.unplaced_keys.iter().filter_map(|key| {
                Some(ReviewedEntity {
                    layer: UNPLACED.into(),
                    cell: UNPLACED.into(),
                    path: path_of(key)?,
                })
            }));
        }
        ChangeSet {
            entities,
            deleted_files: impact.deleted_files,
            changed_files: impact.changed_files,
            layers: self.layers().to_vec(),
        }
    }
}
