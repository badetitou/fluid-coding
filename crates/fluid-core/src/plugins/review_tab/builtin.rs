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

/// Model analysis of the change: matrix, cycles, degrees, unused entities and the delta against
/// the target branch. The first tab shipped through the plugin port.
pub struct StructureTab;

impl ReviewTab for StructureTab {
    fn manifest(&self) -> ReviewTabManifest {
        manifest(
            "structure",
            "Structure",
            ReviewTabKind::Structure,
            &[
                ReviewTabCapability::ModelAnalysis,
                ReviewTabCapability::DiffRead,
            ],
        )
    }
}

/// The model's dependency graph of the change. It reads the same analysis as the matrix tab.
pub struct StructureGraphTab;

impl ReviewTab for StructureGraphTab {
    fn manifest(&self) -> ReviewTabManifest {
        manifest(
            "structure-graph",
            "Structure graph",
            ReviewTabKind::StructureGraph,
            &[ReviewTabCapability::ModelAnalysis],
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

/// Built-in tabs, in review order. They go through the same validation as project plugins.
pub fn builtin_review_tabs() -> Vec<Box<dyn ReviewTab>> {
    vec![
        Box::new(ChangesTab),
        Box::new(StructureTab),
        Box::new(StructureGraphTab),
        Box::new(SessionAnalysisTab),
    ]
}
