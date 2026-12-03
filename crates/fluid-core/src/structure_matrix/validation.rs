use std::collections::{BTreeMap, BTreeSet};

use super::*;

impl StructureMatrix {
    /// Reject a matrix whose cells, edges or ordering cannot be read back.
    ///
    /// The CLI always emits non-empty cells sorted by layer order and domain, sorted domains and
    /// layers ordered by `order`. A duplicate layer/domain, a cell pointing at an unknown row or
    /// column, an empty cell, or an edge index outside `cells` means the JSON is not the shape this
    /// contract was written for.
    pub fn validate(&self) -> Result<(), String> {
        if self.layers.is_empty() {
            return Err("`layers` is empty".into());
        }
        if self.domains.is_empty() {
            return Err("`domains` is empty".into());
        }

        let mut layer_orders = BTreeMap::new();
        let mut previous_layer: Option<(u32, &str)> = None;
        for layer in &self.layers {
            if layer.id.trim().is_empty() {
                return Err("a layer has an empty id".into());
            }
            if layer_orders
                .insert(layer.id.as_str(), layer.order)
                .is_some()
            {
                return Err(format!("layer id `{}` is duplicated", layer.id));
            }
            let key = (layer.order, layer.id.as_str());
            if previous_layer.is_some_and(|previous| previous > key) {
                return Err(format!("layer `{}` is out of order", layer.id));
            }
            previous_layer = Some(key);
        }

        let mut domain_names = BTreeSet::new();
        let mut previous_domain: Option<&str> = None;
        for domain in &self.domains {
            if domain.trim().is_empty() {
                return Err("a domain is empty".into());
            }
            if !domain_names.insert(domain.as_str()) {
                return Err(format!("domain `{domain}` is duplicated"));
            }
            if previous_domain.is_some_and(|previous| previous >= domain.as_str()) {
                return Err(format!("domain `{domain}` is out of order"));
            }
            previous_domain = Some(domain.as_str());
        }

        let mut cell_ids = BTreeSet::new();
        let mut seen_domains = BTreeSet::new();
        let mut previous_cell: Option<(u32, &str, &str)> = None;
        for cell in &self.cells {
            let Some(&order) = layer_orders.get(cell.layer.as_str()) else {
                return Err(format!(
                    "cell `{}` uses unknown layer `{}`",
                    cell.id, cell.layer
                ));
            };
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
            if !cell_ids.insert(cell.id.as_str()) {
                return Err(format!("cell id `{}` is duplicated", cell.id));
            }
            if cell.symbols == 0 {
                return Err(format!("cell `{}` is empty", cell.id));
            }
            if cell.files == Some(0) {
                return Err(format!("cell `{}` has zero files", cell.id));
            }
            seen_domains.insert(cell.domain.as_str());
            let key = (order, cell.layer.as_str(), cell.domain.as_str());
            if previous_cell.is_some_and(|previous| previous > key) {
                return Err(format!("cell `{}` is out of order", cell.id));
            }
            previous_cell = Some(key);
        }
        if let Some(domain) = domain_names
            .iter()
            .find(|domain| !seen_domains.contains(*domain))
        {
            return Err(format!("domain `{domain}` has no cell"));
        }
        if let Some(files) = self.classified_files() {
            if files != self.stats.files {
                return Err(format!(
                    "cells count {files} files but stats.files is {}",
                    self.stats.files
                ));
            }
        }

        for group in self
            .edges
            .iter()
            .chain(self.http_edges.iter().flatten())
            .chain(self.rpc_edges.iter().flatten())
        {
            if group.from >= self.cells.len() {
                return Err(format!(
                    "edge source {} is outside {} cells",
                    group.from,
                    self.cells.len()
                ));
            }
            let mut previous_target = None;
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
                if previous_target.is_some_and(|previous| previous >= *target) {
                    return Err(format!("edge {} targets are out of order", group.from));
                }
                previous_target = Some(*target);
            }
        }
        Ok(())
    }

    /// Total of [`StructureCell::symbols`], i.e. the classified top-level symbols.
    pub fn classified_symbols(&self) -> u64 {
        self.cells.iter().map(|cell| cell.symbols).sum()
    }

    /// Total of [`StructureCell::files`], or `None` when a producer did not attribute files.
    pub fn classified_files(&self) -> Option<u64> {
        self.cells
            .iter()
            .map(|cell| cell.files)
            .try_fold(0, |total, files| files.map(|files| total + files))
    }
}
