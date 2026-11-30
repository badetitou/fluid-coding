//! Pure catalogue of tools backed by a real `fluid-server` HTTP route.
//!
//! This is data only: no I/O, no runtime, no server dependency. The server publishes the table at
//! `GET /api/tools`; the web client renders it instead of a hand-written list. Tools that only exist
//! as aspirational MCP schemas are deliberately absent until a route implements them.

use serde::Serialize;

/// What a tool may do. `Write` means a real server write route exists; it does not mean files are
/// changed without a separate, explicit apply step.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ToolAccess {
    Read,
    /// Changes only the agent browser's current page (ADR-0051); never files or stored state.
    Browse,
    Write,
}

/// Wire descriptor served as camelCase JSON and validated by the shared zod schema.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolDescriptor {
    pub name: &'static str,
    pub summary: &'static str,
    pub access: ToolAccess,
    /// Comma-separated parameter names; optional parameters end in `?`. Empty means no parameters.
    pub params: &'static str,
}

/// Every entry names a route registered in `fluid-server/src/routes/mod.rs`. Keep both sides in sync
/// when a route is added or removed; the fixture test in this module pins the exact wire shape.
pub const TOOL_CATALOG: &[ToolDescriptor] = &[
    ToolDescriptor {
        name: "get_matrix",
        summary: "Layer × domain matrix for the active workspace.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "get_entity",
        summary: "One entity by stable key, with tags and note.",
        access: ToolAccess::Read,
        params: "key",
    },
    ToolDescriptor {
        name: "get_relations",
        summary: "Relations of one entity, incoming or outgoing.",
        access: ToolAccess::Read,
        params: "key, direction?",
    },
    ToolDescriptor {
        name: "get_impact",
        summary: "Changed and distance-weighted impacted cells.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "get_changes",
        summary: "Working-tree diffs of the active project, per file.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "get_checks",
        summary: "Server-derived index and tag checks.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "list_tags",
        summary: "Durable tag assignments with provenance and status.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "list_tasks",
        summary: "Filtered tasks from the normalized task board.",
        access: ToolAccess::Read,
        params: "statuses?, source?, labels?, milestone?, parent?, search?, limit?, offset?",
    },
    ToolDescriptor {
        name: "get_task",
        summary: "One task by stable key.",
        access: ToolAccess::Read,
        params: "key",
    },
    ToolDescriptor {
        name: "task_brief",
        summary: "Deterministic brief for a task, with optional context.",
        access: ToolAccess::Read,
        params: "key, files?, commands?, rules?",
    },
    ToolDescriptor {
        name: "list_patches",
        summary: "Stored patch proposals awaiting review.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "open_url",
        summary: "Open an http(s) URL in the agent browser panel and load its page.",
        access: ToolAccess::Browse,
        params: "url",
    },
    ToolDescriptor {
        name: "read_page_text",
        summary: "Visible text and title of the page the agent browser has open.",
        access: ToolAccess::Read,
        params: "",
    },
    ToolDescriptor {
        name: "upsert_tag",
        summary: "Upsert a durable tag; the server accepts any status except rejected.",
        access: ToolAccess::Write,
        params: "id?, target, tags, provenance, status?",
    },
    ToolDescriptor {
        name: "propose_patch",
        summary: "Store a patch proposal for review; this never applies it.",
        access: ToolAccess::Write,
        params: "id?, taskKey, files, summary",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const FIXTURE: &str = include_str!("../../../fixtures/contracts/tools.json");

    #[test]
    fn catalog_matches_the_shared_fixture() {
        let expected: Value = serde_json::from_str(FIXTURE).expect("fixture json");
        let serialized = serde_json::to_value(TOOL_CATALOG).expect("serialize catalog");
        assert_eq!(serialized, expected);
    }

    #[test]
    fn catalog_has_unique_names_and_only_backed_writes() {
        let mut names: Vec<&str> = TOOL_CATALOG.iter().map(|tool| tool.name).collect();
        names.sort_unstable();
        assert!(names.windows(2).all(|pair| pair[0] != pair[1]));
        let writes: Vec<&str> = TOOL_CATALOG
            .iter()
            .filter(|tool| tool.access == ToolAccess::Write)
            .map(|tool| tool.name)
            .collect();
        assert_eq!(writes, ["upsert_tag", "propose_patch"]);
    }
}
