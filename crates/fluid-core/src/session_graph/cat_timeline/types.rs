//! Serde structs for the coding-agent-timeline (CAT) data, version 2. Field names are CAT's own
//! (`docs/data.schema.json` in `Evref-BL/coding-agent-timeline`), so the JSON is what CAT's
//! `readData` reads. Tuples and flat integer lists keep CAT's positional layout.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The data version this module writes.
pub const CAT_VERSION: u8 = 2;

/// What the caller supplies; `fluid-core` reads no clock, so `built` comes in as an argument.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatOptions {
    /// The one entry of `projects`.
    pub project: String,
    /// ISO 8601 build time; absent in the dataset when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatKind {
    pub n: String,
    pub c: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatSession {
    pub id: String,
    pub uid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    pub title: String,
    pub p: usize,
    pub entry: String,
    pub a: i64,
    pub b: i64,
    pub cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatPrompt {
    pub s: usize,
    pub t: i64,
    pub e: i64,
    pub k: u8,
    pub x: String,
    pub br: String,
    /// `[input, output, cache_read, cache_write, requests, reasoning]`.
    pub tk: [u64; 6],
    pub m: String,
    pub c: f64,
}

/// `[session, launching call or -1, span id]`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatAgent(pub usize, pub i64, pub String);

/// `[start, session, prompt or -1, input, output, cache_read, cache_write, cost or null]`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatRequest(
    pub i64,
    pub usize,
    pub i64,
    pub u64,
    pub u64,
    pub u64,
    pub u64,
    pub Option<f64>,
);

/// `[start, agent, prompt or -1, input, output, cache_read, cache_write, cost or null, turn]`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatAgentRequest(
    pub i64,
    pub usize,
    pub i64,
    pub u64,
    pub u64,
    pub u64,
    pub u64,
    pub Option<f64>,
    pub i64,
);

/// The dataset CAT's page reads. Lists CAT requires but fluid does not map are written empty.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatDataset {
    pub v: u8,
    pub t0: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<String>,
    pub kinds: Vec<CatKind>,
    pub projects: Vec<String>,
    pub sessions: Vec<CatSession>,
    pub prompts: Vec<CatPrompt>,
    pub tools: Vec<String>,
    pub details: Vec<String>,
    /// 8 integers per call: start, duration (tenths), kind, session, flags, tool, detail, prompt.
    pub calls: Vec<i64>,
    pub agents: Vec<CatAgent>,
    pub call_agents: Vec<usize>,
    pub requests: Vec<CatRequest>,
    pub agent_requests: Vec<CatAgentRequest>,
    pub fail_classes: Vec<String>,
    /// 4 integers per failed call: call, class, pattern, message.
    pub fails: Vec<usize>,
    pub fail_pats: Vec<String>,
    pub fail_msgs: Vec<String>,
    pub compactions: Vec<Value>,
    pub api_errors: Vec<Value>,
    pub repos: Vec<String>,
    pub repo_projects: Vec<Vec<usize>>,
    pub commit_urls: BTreeMap<String, String>,
    pub commits: Vec<Value>,
    pub prs: Vec<Value>,
    pub releases: Vec<Value>,
    pub plugins: BTreeMap<String, Value>,
}
