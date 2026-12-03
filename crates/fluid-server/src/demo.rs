use fluid_core::Task;
use fluid_index::{Changed as IndexedChanged, DemoFields};

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Demo {
    pub changed: Changed,
    pub tasks: Vec<Task>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub files: Vec<String>,
}

pub fn load() -> Result<Demo, serde_json::Error> {
    serde_json::from_str(include_str!("../fixtures/demo.json"))
}

/// One shape for the rest of the server, whether the workspace came from a real project or fixtures.
impl From<Demo> for DemoFields {
    fn from(demo: Demo) -> Self {
        Self {
            changed: IndexedChanged {
                files: demo.changed.files,
            },
            tasks: demo.tasks,
            generation: "demo@2026-11-25".into(),
            warnings: Vec::new(),
        }
    }
}
