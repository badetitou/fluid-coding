//! The matrix emitted by `structure analyze` (ADR-0061).
//!
//! Structure owns the layer × domain classification. These structs are the canonical, pure mirror
//! of its JSON: [`StructureMatrix::validate`] checks the cross-references and the stable ordering
//! before a caller can render a cell or an edge. The top-level object stays open to additive
//! Structure releases; the nested objects are closed with `deny_unknown_fields`, so a field added
//! there is a deliberate contract change.
//!
//! The wire keeps Structure's snake_case names and its index-based edge groups. A cell's `symbols`
//! is the number of top-level symbols Structure calls `size` (`cell_symbols` paginates that list);
//! `stats.files` and `stats.symbols` count the whole analysed graph, so `symbols` is not a file
//! count when one source file declares several top-level symbols. `files` is optional: the raw
//! Structure matrix does not attribute files to cells, so only an adapter that has the symbol files
//! can fill it.

use serde::{Deserialize, Deserializer, Serialize};

/// One `structure analyze .` matrix.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureMatrix {
    /// Name of the analysed root; with several roots, the first root's name.
    pub project: String,
    /// Language of the analysed root; with several roots, the first root's language.
    pub language: String,
    /// Analysed roots of a multi-root matrix. Omitted for a single root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub projects: Option<Vec<StructureProject>>,
    /// Layer definitions present in the matrix, sorted by `order` (ties by layer id).
    pub layers: Vec<StructureLayer>,
    /// Matrix columns, sorted lexicographically. Every domain has at least one non-empty cell.
    pub domains: Vec<String>,
    /// Non-empty cells only, sorted by (layer order, layer id, domain).
    pub cells: Vec<StructureCell>,
    /// Call/use edges grouped by source cell index. Indices refer to [`Self::cells`].
    pub edges: Vec<StructureEdgeGroup>,
    /// HTTP-only edges, same shape as [`Self::edges`]. Omitted when empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub http_edges: Option<Vec<StructureEdgeGroup>>,
    /// GWT RPC-only edges, same shape as [`Self::edges`]. Omitted when empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub rpc_edges: Option<Vec<StructureEdgeGroup>>,
    /// Whole-graph counters, including symbols inside top-level cell members.
    pub stats: StructureMatrixStats,
    /// Analysis warnings, for example an indexer failure or a stale index. Omitted when empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub warnings: Option<Vec<String>>,
    /// Opaque analysis generation, set by the caller for cache invalidation. Omitted when zero.
    #[serde(default, skip_serializing_if = "generation_is_zero")]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub generation: Option<u64>,
    /// Module tree whose leaves are [`Self::domains`]. Omitted when domains are name roots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub domain_tree: Option<Vec<StructureDomainNode>>,
}

/// One analysed root of a multi-root matrix.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureProject {
    /// Root name used as the prefix of symbol ids, files and domains.
    pub name: String,
    /// Path of the analysed root, as Structure received it.
    pub root: String,
    /// Language of this root.
    pub language: String,
}

/// Definition of one matrix row.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureLayer {
    /// Layer id used in cell ids (`layer:domain`).
    pub id: String,
    /// Text shown for the layer.
    pub label: String,
    /// Row order, top to bottom.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub order: u32,
}

/// One non-empty layer × domain cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureCell {
    /// `<layer>:<domain>`; [`StructureMatrix::validate`] checks the join.
    pub id: String,
    /// Row id, known to [`StructureMatrix::layers`].
    pub layer: String,
    /// Column, known to [`StructureMatrix::domains`].
    pub domain: String,
    /// Source files that contain at least one top-level symbol of this cell.
    ///
    /// Structure's raw matrix counts symbols, not files, and does not expose the attribution
    /// needed to compute this. It is therefore present only when the producer could supply it;
    /// when every cell has a value, [`StructureMatrix::classified_files`] checks it against
    /// [`StructureMatrixStats::files`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub files: Option<u64>,
    /// Number of top-level symbols in the cell. Always positive: empty cells are omitted.
    ///
    /// This is Structure's `size` field; the reader accepts either name while the canonical
    /// contract exposes the clearer one.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub symbols: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StructureCellWire {
    id: String,
    layer: String,
    domain: String,
    #[serde(default)]
    files: Option<u64>,
    #[serde(default)]
    symbols: Option<u64>,
    #[serde(default)]
    size: Option<u64>,
}

impl<'de> Deserialize<'de> for StructureCell {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = StructureCellWire::deserialize(deserializer)?;
        let symbols = match (wire.symbols, wire.size) {
            (Some(_), Some(_)) => {
                return Err(serde::de::Error::custom(
                    "a cell cannot have both `symbols` and `size`",
                ));
            }
            (Some(symbols), None) | (None, Some(symbols)) => symbols,
            (None, None) => return Err(serde::de::Error::missing_field("symbols")),
        };
        Ok(Self {
            id: wire.id,
            layer: wire.layer,
            domain: wire.domain,
            files: wire.files,
            symbols,
        })
    }
}

/// Directed edges from one cell; indices refer to [`StructureMatrix::cells`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureEdgeGroup {
    /// Source cell index.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub from: usize,
    /// `[target index, weight]`, sorted by target index. Weights are positive.
    #[cfg_attr(feature = "ts", ts(type = "Array<[number, number]>"))]
    pub targets: Vec<(usize, u64)>,
}

/// Whole-graph counters emitted by Structure.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureMatrixStats {
    /// Distinct source files seen by the analyser.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub files: u64,
    /// All symbols, including members of the top-level symbols counted in [`StructureCell::symbols`].
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub symbols: u64,
    /// Raw graph edges before the cell-level aggregation.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub edges: u64,
    /// Wall-clock duration of the analysis.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub elapsed_ms: u64,
}

/// A node of the module tree; only leaves carry a matrix domain.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct StructureDomainNode {
    /// Collapsed module path shown for this node.
    pub label: String,
    /// Matrix domain, on leaves only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub domain: Option<String>,
    /// Number of top-level symbols below this node.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub size: u64,
    /// Nested modules, in display order.
    pub children: Vec<StructureDomainNode>,
}

fn generation_is_zero(value: &Option<u64>) -> bool {
    matches!(value, None | Some(0))
}

mod validation;

#[cfg(test)]
#[path = "structure_matrix_tests.rs"]
mod tests;
