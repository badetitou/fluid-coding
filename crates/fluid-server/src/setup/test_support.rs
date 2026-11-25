//! Route/integration tests. Every test uses a temp workspace, home and index via environment
//! overrides, so the real home directory is never touched.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use fluid_core::PROJECTS_INDEX_PATH;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::AppState;

static ENV_LOCK: Mutex<()> = Mutex::new(());

const VARS: [&str; 4] = [
    "FLUID_WORKSPACE",
    "FLUID_CODING_HOME",
    "FLUID_PROJECTS_INDEX",
    "FLUID_LLM_CMD",
];

struct EnvGuard {
    _lock: MutexGuard<'static, ()>,
    previous: Vec<(&'static str, Option<OsString>)>,
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (name, value) in &self.previous {
            unsafe {
                match value {
                    Some(value) => std::env::set_var(name, value),
                    None => std::env::remove_var(name),
                }
            }
        }
    }
}

pub(crate) struct Sandbox {
    base: PathBuf,
    _env: EnvGuard,
}

impl Sandbox {
    pub(crate) fn new() -> Self {
        let lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let previous = VARS
            .iter()
            .map(|name| (*name, std::env::var_os(name)))
            .collect();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("fluid-setup-{nanos}-{}", std::process::id()));
        let workspace = base.join("workspace");
        let home = base.join("home");
        fs::create_dir_all(&workspace).expect("workspace");
        fs::create_dir_all(&home).expect("home");
        unsafe {
            std::env::set_var("FLUID_WORKSPACE", &workspace);
            std::env::set_var("FLUID_CODING_HOME", &home);
            std::env::set_var("FLUID_PROJECTS_INDEX", home.join(PROJECTS_INDEX_PATH));
            std::env::set_var("FLUID_LLM_CMD", "fluid-setup-llm-not-installed");
        }
        Self {
            base,
            _env: EnvGuard {
                _lock: lock,
                previous,
            },
        }
    }

    pub(crate) fn workspace(&self) -> PathBuf {
        self.base.join("workspace")
    }

    pub(crate) fn home(&self) -> PathBuf {
        self.base.join("home")
    }

    pub(crate) fn router(&self) -> Router {
        let state = AppState::try_new().expect("state");
        Router::new().nest("/api", crate::routes::api(state))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

pub(crate) async fn call(
    router: &Router,
    method: Method,
    uri: &str,
    body: Value,
) -> (StatusCode, Value) {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1_000_000)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

pub(crate) fn guided(root: &Path, plugins: &[&str]) -> Value {
    json!({
        "mode": "guided",
        "guided": {
            "name": "Atlas",
            "root": root.to_string_lossy(),
            "repos": [],
            "languages": [],
            "plugins": plugins,
            "trust": "propose",
            "taskProvider": "local"
        }
    })
}

pub(crate) fn checkout(root: &Path, relative: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.join(".git")).expect("git checkout");
    path
}
