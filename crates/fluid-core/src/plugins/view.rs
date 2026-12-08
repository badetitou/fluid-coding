//! The View port (ADR-0064 R4e): a View plugin is a `web` renderer bound to a UI slot and to one
//! analysis result, or to a kernel source (`diff`, `sessions`). It ships no code: the web keeps one
//! renderer per [`ViewRenderer`] and the manifest picks a renderer and a binding. The review bar is
//! the View plugins of slot [`REVIEW_TAB_SLOT`], read from the registry.

use serde::{Deserialize, Serialize};

use super::{
    CURRENT_CONTRACT_VERSION, PluginHost, PluginKind, PluginManifest, PluginRefusal,
    PluginRegistry, PluginRuntime, PluginSource, PortHandle, ReviewTabKind, analysis_result,
    is_valid_plugin_id,
};

/// The UI slot of the review bar.
pub const REVIEW_TAB_SLOT: &str = "review.tab";

/// The renderer a View uses; the web keeps one per kind.
pub type ViewRenderer = ReviewTabKind;

/// Data the kernel itself serves to a View, not an analysis.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ViewSource {
    /// The diff of the reviewed branch.
    Diff,
    /// The agent sessions that produced the change.
    Sessions,
}

/// What a View reads: one result of an analysis (`structure` + `graph` is `structure.graph`), or a
/// kernel source.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum ViewBinding {
    Analysis { analysis: String, result: String },
    Source { source: ViewSource },
}

impl ViewBinding {
    /// The `<analysis>.<result>` name, for an analysis binding.
    pub fn result_name(&self) -> Option<String> {
        match self {
            Self::Analysis { analysis, result } => Some(format!("{analysis}.{result}")),
            Self::Source { .. } => None,
        }
    }

    pub(crate) fn analysis(analysis: &str, result: &str) -> Self {
        Self::Analysis {
            analysis: analysis.into(),
            result: result.into(),
        }
    }

    fn describe(&self) -> String {
        self.result_name().unwrap_or_else(|| match self {
            Self::Source { source } => format!("{source:?}").to_lowercase(),
            Self::Analysis { .. } => String::new(),
        })
    }
}

impl ReviewTabKind {
    /// What a renderer of this kind reads by default: the one binding whose data it draws. `None`
    /// for `plugin-result`, which draws any plugin result and so needs the View to name one.
    pub fn reads(self) -> Option<ViewBinding> {
        match self {
            Self::Changes => Some(ViewBinding::Source {
                source: ViewSource::Diff,
            }),
            Self::SessionAnalysis => Some(ViewBinding::Source {
                source: ViewSource::Sessions,
            }),
            Self::StructureMatrix => Some(ViewBinding::analysis("structure", "matrix")),
            Self::StructureGraph => Some(ViewBinding::analysis("structure", "graph")),
            Self::PluginResult => None,
        }
    }

    /// Whether a renderer of this kind can draw `binding`. The typed renderers draw their one
    /// result; `plugin-result` draws any analysis result that no typed renderer owns.
    pub fn draws(self, binding: &ViewBinding) -> bool {
        match self.reads() {
            Some(own) => &own == binding,
            None => is_plugin_result(binding),
        }
    }

    /// The renderer that draws `binding`, when the web ships one: a typed renderer first, then
    /// `plugin-result`. A built-in result without a renderer (`model.status`) stays undrawn.
    pub fn reading(binding: &ViewBinding) -> Option<Self> {
        [
            Self::Changes,
            Self::SessionAnalysis,
            Self::StructureMatrix,
            Self::StructureGraph,
            Self::PluginResult,
        ]
        .into_iter()
        .find(|kind| kind.draws(binding))
    }

    fn reads_text(self) -> String {
        self.reads().map_or_else(
            || "plugin analysis results".to_string(),
            |binding| binding.describe(),
        )
    }
}

/// Results the kernel's own analyses offer; each has a typed shape, so it is never a plugin's.
const BUILTIN_RESULTS: [&str; 5] = [
    analysis_result::MODEL_STATUS,
    analysis_result::MODEL_ANALYSIS,
    analysis_result::STRUCTURE_MATRIX,
    analysis_result::STRUCTURE_GRAPH,
    analysis_result::STRUCTURE_IMPACT,
];

/// An analysis binding whose result is not one of the built-in typed results.
fn is_plugin_result(binding: &ViewBinding) -> bool {
    binding
        .result_name()
        .is_some_and(|name| !BUILTIN_RESULTS.contains(&name.as_str()))
}

/// A View manifest's `config`. Both fields are optional: a renderer alone reads its default
/// binding; a binding alone picks the renderer that draws it.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ViewConfig {
    #[serde(default)]
    pub renderer: Option<ViewRenderer>,
    #[serde(default)]
    pub binding: Option<ViewBinding>,
}

/// A View whose renderer and binding resolved against the registry: what `PortHandle::View` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedView {
    pub renderer: ViewRenderer,
    pub binding: ViewBinding,
}

fn builtin(id: &str, title: &str, renderer: ViewRenderer) -> PluginManifest {
    builtin_reading(id, title, renderer, renderer.reads())
}

fn builtin_reading(
    id: &str,
    title: &str,
    renderer: ViewRenderer,
    binding: Option<ViewBinding>,
) -> PluginManifest {
    PluginManifest {
        id: id.into(),
        label: title.into(),
        kind: PluginKind::View,
        version: env!("CARGO_PKG_VERSION").into(),
        capabilities: vec![renderer.required_capability().to_string()],
        config: Some(serde_json::json!({
            "renderer": renderer,
            "binding": binding,
        })),
        runtime: PluginRuntime::Web,
        host: PluginHost::Web,
        entry: String::new(),
        permissions: Vec::new(),
        slots: vec![REVIEW_TAB_SLOT.into()],
        contract_version: CURRENT_CONTRACT_VERSION,
    }
}

/// The built-in review tabs as View manifests, in review order. The id is the URL segment under
/// `/review/`; `analysis` keeps the session-analysis URL (ADR-0059).
pub fn builtin_view_manifests() -> Vec<PluginManifest> {
    vec![
        builtin("changes", "Changes", ReviewTabKind::Changes),
        builtin(
            "analysis",
            "Session analysis",
            ReviewTabKind::SessionAnalysis,
        ),
        builtin(
            "structure-matrix",
            "Structure",
            ReviewTabKind::StructureMatrix,
        ),
        builtin("structure-graph", "Graph", ReviewTabKind::StructureGraph),
        // The built-in analyses without a typed renderer are drawn by `plugin-result` (#311): the
        // groups, table and annotations shapes. Each id differs from its analysis id (one registry).
        builtin_reading(
            "change-shape-groups",
            "Change shape",
            ReviewTabKind::PluginResult,
            Some(ViewBinding::analysis("change-shape", "groups")),
        ),
        builtin_reading(
            "linked-tests-report",
            "Linked tests",
            ReviewTabKind::PluginResult,
            Some(ViewBinding::analysis("linked-tests", "report")),
        ),
        builtin_reading(
            "blast-radius-annotations",
            "Blast radius",
            ReviewTabKind::PluginResult,
            Some(ViewBinding::analysis("blast-radius", "annotations")),
        ),
        // On demand (#319): the tab shows an idle state and runs the agent only on a click.
        builtin_reading(
            "ai-review-findings",
            "AI review",
            ReviewTabKind::PluginResult,
            Some(ViewBinding::analysis("ai-review", "findings")),
        ),
    ]
}

/// Ids of the built-in review tabs that read a result of `analysis`: a project that switches the
/// analysis off loses these tabs too, instead of keeping them listed and unbound.
pub fn builtin_views_reading(analysis: &str) -> Vec<String> {
    builtin_view_manifests()
        .into_iter()
        .filter(|manifest| {
            let config: Option<ViewConfig> = manifest
                .config
                .clone()
                .and_then(|value| serde_json::from_value(value).ok());
            matches!(
                config.and_then(|config| config.binding),
                Some(ViewBinding::Analysis { analysis: name, .. }) if name == analysis
            )
        })
        .map(|manifest| manifest.id)
        .collect()
}

/// One tab of the review bar: a View plugin of slot `review.tab`. An unbound one is listed with the
/// reason, so the user sees why it does not render.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTabEntry {
    pub id: String,
    pub title: String,
    pub version: String,
    pub source: PluginSource,
    pub bound: bool,
    /// The analysis this tab reads runs only when the reviewer asks (`AnalysisPort::on_demand`): the
    /// tab shows an idle state with a "Run" action instead of loading the result.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_demand: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer: Option<ViewRenderer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding: Option<ViewBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unbound_reason: Option<String>,
}

/// `GET /api/review/tabs`: the registry's View plugins of slot `review.tab`, then what was refused.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReviewTabsView {
    pub tabs: Vec<ReviewTabEntry>,
    #[serde(default)]
    pub errors: Vec<PluginRefusal>,
}

impl PluginRegistry {
    /// Why `manifest` cannot render, or the renderer and binding it resolves to. Reads the registry:
    /// an analysis binding needs a bound analysis that offers the result.
    fn resolve_view(&self, manifest: &PluginManifest) -> Result<ResolvedView, String> {
        if !is_valid_plugin_id(&manifest.id) {
            return Err("its id is not a valid review URL segment".into());
        }
        let config: ViewConfig = match &manifest.config {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|error| format!("its config is invalid: {error}"))?,
            None => ViewConfig::default(),
        };
        let binding = match (&config.binding, config.renderer) {
            (Some(binding), _) => binding.clone(),
            (None, Some(renderer)) => renderer.reads().ok_or_else(|| {
                "renderer `plugin-result` needs a binding to the analysis result it draws"
                    .to_string()
            })?,
            (None, None) => return Err("it declares neither a renderer nor a binding".into()),
        };
        if let ViewBinding::Analysis { analysis, .. } = &binding {
            let name = binding.result_name().unwrap_or_default();
            match self.manifest(analysis).map(|m| m.kind) {
                Some(PluginKind::Analysis) => {}
                _ => return Err(format!("analysis `{analysis}` is not registered")),
            }
            let Some(port) = self.analysis(analysis) else {
                return Err(format!("analysis `{analysis}` is registered but not bound"));
            };
            if !port.results().contains(&name) {
                return Err(format!("analysis `{analysis}` offers no result `{name}`"));
            }
        }
        let renderer = match config.renderer {
            Some(renderer) if renderer.draws(&binding) => renderer,
            Some(renderer) => {
                return Err(format!(
                    "renderer `{}` reads `{}`, not `{}`",
                    serde_json::to_value(renderer)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_default(),
                    renderer.reads_text(),
                    binding.describe()
                ));
            }
            None => ReviewTabKind::reading(&binding)
                .ok_or_else(|| format!("no renderer draws `{}`", binding.describe()))?,
        };
        Ok(ResolvedView { renderer, binding })
    }

    /// Binds every View whose renderer and binding resolve; the others stay listed, unbound, with
    /// the reason. Call after the analyses are bound. Views already bound are left alone.
    pub fn bind_views(&mut self) {
        let pending: Vec<PluginManifest> = self
            .manifests(PluginKind::View)
            .filter(|manifest| !self.is_bound(&manifest.id))
            .cloned()
            .collect();
        for manifest in pending {
            match self.resolve_view(&manifest) {
                Ok(resolved) => {
                    // The kind is View, so the handle matches and the id is registered.
                    let _ = self.bind(&manifest.id, PortHandle::View(resolved));
                }
                Err(reason) => self.note_unbound(&manifest.id, reason),
            }
        }
    }

    /// The review bar: View plugins of slot `review.tab`, in registration order.
    pub fn review_tabs(&self, refused: Vec<PluginRefusal>) -> ReviewTabsView {
        let tabs = self
            .manifests(PluginKind::View)
            .filter(|manifest| manifest.slots.iter().any(|slot| slot == REVIEW_TAB_SLOT))
            .map(|manifest| {
                let resolved = self.resolved_view(&manifest.id);
                let on_demand = resolved.as_ref().is_some_and(|view| match &view.binding {
                    ViewBinding::Analysis { analysis, .. } => {
                        self.analysis(analysis).is_some_and(|port| port.on_demand())
                    }
                    ViewBinding::Source { .. } => false,
                });
                ReviewTabEntry {
                    on_demand,
                    id: manifest.id.clone(),
                    title: manifest.label.clone(),
                    version: manifest.version.clone(),
                    source: self
                        .source_of(&manifest.id)
                        .unwrap_or(PluginSource::Installed),
                    bound: resolved.is_some(),
                    renderer: resolved.as_ref().map(|view| view.renderer),
                    binding: resolved.map(|view| view.binding),
                    unbound_reason: self.unbound_reason_of(&manifest.id),
                }
            })
            .collect();
        ReviewTabsView {
            tabs,
            errors: refused,
        }
    }
}
