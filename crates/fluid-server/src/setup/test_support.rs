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

use crate::{AppState, setup::set_pharo_tools_missing};

static ENV_LOCK: Mutex<()> = Mutex::new(());

const VARS: [&str; 5] = [
    "FLUID_WORKSPACE",
    "FLUID_CODING_HOME",
    "FLUID_PROJECTS_INDEX",
    "FLUID_LLM_CMD",
    "PATH",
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
        let bin = base.join("bin");
        fs::create_dir_all(&workspace).expect("workspace");
        fs::create_dir_all(&home).expect("home");
        fs::create_dir_all(&bin).expect("tool bin");
        write_fake_tool(&bin, "node");
        write_fake_tool(&bin, "npx");
        let original_path = std::env::var_os("PATH").unwrap_or_default();
        let mut path = OsString::from(&bin);
        path.push(":");
        path.push(original_path);
        unsafe {
            std::env::set_var("FLUID_WORKSPACE", &workspace);
            std::env::set_var("FLUID_CODING_HOME", &home);
            std::env::set_var("FLUID_PROJECTS_INDEX", home.join(PROJECTS_INDEX_PATH));
            std::env::set_var("FLUID_LLM_CMD", "fluid-setup-llm-not-installed");
            std::env::set_var("PATH", path);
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

    /// Force the missing-tool branch without depending on what the real PATH contains.
    pub(crate) fn without_pharo_tools(&self) {
        set_pharo_tools_missing(true);
    }

    pub(crate) fn router(&self) -> Router {
        let state = AppState::try_new().expect("state");
        Router::new().nest("/api", crate::routes::api(state))
    }
}

#[cfg(unix)]
fn write_fake_tool(bin: &Path, name: &str) {
    use std::os::unix::fs::PermissionsExt;

    let path = bin.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").expect("fake tool");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("fake tool mode");
}

#[cfg(not(unix))]
fn write_fake_tool(bin: &Path, name: &str) {
    fs::write(bin.join(name), "@echo off\n").expect("fake tool");
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        set_pharo_tools_missing(false);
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

pub(crate) const PHARO_REMOTE: &str = "https://github.com/badetitou/Model.git";

pub(crate) fn pharo_chat(remote_url: &str) -> Value {
    json!({
        "mode": "chat",
        "text": format!("Set up {remote_url} as a Pharo project"),
        "guided": {
            "name": "",
            "root": "",
            "kind": "pharo",
            "repos": [],
            "languages": [],
            "plugins": [],
            "trust": "propose",
            "taskProvider": "github"
        }
    })
}

pub(crate) fn checkout(root: &Path, relative: &str) -> PathBuf {
    let path = root.join(relative);
    fs::create_dir_all(path.join(".git")).expect("git checkout");
    path
}
