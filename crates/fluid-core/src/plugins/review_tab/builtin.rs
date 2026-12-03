use super::{ReviewTab, ReviewTabCapability, ReviewTabKind, ReviewTabManifest};

fn manifest(
    id: &str,
    title: &str,
    kind: ReviewTabKind,
    capabilities: &[ReviewTabCapability],
) -> ReviewTabManifest {
    ReviewTabManifest {
        id: id.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        title: title.into(),
        kind,
        capabilities: capabilities.to_vec(),
    }
}

/// The diff of the reviewed branch, with the decision bar.
pub struct ChangesTab;

impl ReviewTab for ChangesTab {
    fn manifest(&self) -> ReviewTabManifest {
        manifest(
            "changes",
            "Changes",
            ReviewTabKind::Changes,
            &[ReviewTabCapability::DiffRead],
        )
    }
}

/// Agent sessions that produced the change. The id keeps the `/review/analysis` URL.
pub struct SessionAnalysisTab;

impl ReviewTab for SessionAnalysisTab {
    fn manifest(&self) -> ReviewTabManifest {
        manifest(
            "analysis",
            "Session analysis",
            ReviewTabKind::SessionAnalysis,
            &[ReviewTabCapability::SessionsRead],
        )
    }
}

/// The Structure analysis plugin's matrix view (ADR-0063): layers by domains, with the impact overlay.
pub struct StructureMatrixTab;

impl ReviewTab for StructureMatrixTab {
    fn manifest(&self) -> ReviewTabManifest {
        manifest(
            "structure",
            "Structure",
            ReviewTabKind::StructureMatrix,
            &[ReviewTabCapability::StructureRead],
        )
    }
}

/// The Structure analysis plugin's graph view: placed entities and their edges, grouped by cell.
pub struct StructureGraphTab;

impl ReviewTab for StructureGraphTab {
    fn manifest(&self) -> ReviewTabManifest {
        manifest(
            "graph",
            "Graph",
            ReviewTabKind::StructureGraph,
            &[ReviewTabCapability::StructureRead],
        )
    }
}

/// Built-in tabs, in review order. They go through the same validation as project plugins.
pub fn builtin_review_tabs() -> Vec<Box<dyn ReviewTab>> {
    vec![
        Box::new(ChangesTab),
        Box::new(SessionAnalysisTab),
        Box::new(StructureMatrixTab),
        Box::new(StructureGraphTab),
    ]
}
