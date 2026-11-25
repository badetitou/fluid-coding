use fluid_core::{CodeGraph, MatrixSpec, Task};

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Demo {
    pub graph: CodeGraph,
    pub spec: MatrixSpec,
    pub changed: Changed,
    pub tags: Vec<fluid_core::TagAssignment>,
    pub tasks: Vec<Task>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub files: Vec<String>,
    pub symbols: Vec<String>,
}

pub fn load() -> Result<Demo, serde_json::Error> {
    serde_json::from_str(include_str!("../fixtures/demo.json"))
}
