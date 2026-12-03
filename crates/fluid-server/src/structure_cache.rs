//! The last Structure matrix, keyed by the analysed directory and its clean commit. A dirty checkout
//! is never stored (see `fluid_index::clean_head_commit`), so a stored matrix always matches its key.

use std::sync::Arc;

use fluid_core::StructureMatrix;

#[derive(Default)]
pub(crate) struct MatrixCache {
    entry: Option<(String, Arc<StructureMatrix>)>,
}

impl MatrixCache {
    pub(crate) fn get(&self, key: &str) -> Option<Arc<StructureMatrix>> {
        self.entry
            .as_ref()
            .filter(|(cached, _)| cached == key)
            .map(|(_, matrix)| Arc::clone(matrix))
    }

    /// Replaces the entry: only the latest analysis is kept, so memory stays bounded.
    pub(crate) fn store(&mut self, key: String, matrix: Arc<StructureMatrix>) {
        self.entry = Some((key, matrix));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::MatrixCache;
    use fluid_core::{StructureMatrix, StructureMatrixStats};

    fn matrix(project: &str) -> Arc<StructureMatrix> {
        Arc::new(StructureMatrix {
            project: project.into(),
            language: "java".into(),
            projects: None,
            layers: Vec::new(),
            domains: Vec::new(),
            cells: Vec::new(),
            edges: Vec::new(),
            http_edges: None,
            rpc_edges: None,
            stats: StructureMatrixStats {
                files: 0,
                symbols: 0,
                edges: 0,
                elapsed_ms: 0,
            },
            warnings: None,
            generation: None,
            domain_tree: None,
        })
    }

    #[test]
    fn a_stored_matrix_is_returned_only_for_its_own_key() {
        let mut cache = MatrixCache::default();
        assert!(cache.get("/repo@abc").is_none());
        cache.store("/repo@abc".into(), matrix("first"));
        assert_eq!(cache.get("/repo@abc").expect("hit").project, "first");
        assert!(cache.get("/repo@def").is_none(), "a new commit must miss");
        assert!(
            cache.get("/other@abc").is_none(),
            "another directory must miss"
        );
    }

    #[test]
    fn storing_replaces_the_previous_entry() {
        let mut cache = MatrixCache::default();
        cache.store("/repo@abc".into(), matrix("first"));
        cache.store("/repo@def".into(), matrix("second"));
        assert!(cache.get("/repo@abc").is_none());
        assert_eq!(cache.get("/repo@def").expect("hit").project, "second");
    }
}
