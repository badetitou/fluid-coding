//! Tests of the process runtime against the scripted Python reference plugins in
//! `fixtures/process/` and the shared wire fixture `fixtures/contracts/process-plugin.json`.

pub(crate) mod analysis_tests;
mod bind_tests;
mod client_tests;
mod contract_tests;
mod forge_tests;
pub(crate) mod inspect_tests;
mod secrets_tests;

use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use fluid_core::PluginManifest;
use serde_json::{Value, json};
use tracing_subscriber::fmt::MakeWriter;

use super::spec::ProcessSpec;

pub(crate) fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/process")
}

pub(super) fn script(name: &str) -> String {
    fixture_dir().join(name).to_string_lossy().into_owned()
}

/// The shared wire fixture (`fixtures/contracts/process-plugin.json`).
pub(super) fn contract() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/contracts");
    let text = std::fs::read_to_string(path.join("process-plugin.json")).expect("fixture");
    serde_json::from_str(&text).expect("fixture json")
}

/// An installed `process` manifest that runs `python3 -I <script> <args...>`.
pub(super) fn manifest(
    id: &str,
    kind: &str,
    script_name: &str,
    args: &[&str],
    extra: Value,
    capabilities: &[&str],
) -> PluginManifest {
    let mut argv = vec![json!("-I"), json!(script(script_name))];
    argv.extend(args.iter().map(|arg| json!(arg)));
    let mut config = json!({ "command": "python3", "args": argv, "timeoutMs": 20_000 });
    if let (Some(config), Some(extra)) = (config.as_object_mut(), extra.as_object()) {
        config.extend(extra.clone());
    }
    serde_json::from_value(json!({
        "id": id, "label": id, "kind": kind, "version": "1.0.0", "runtime": "process",
        "capabilities": capabilities, "config": config,
    }))
    .expect("manifest")
}

pub(super) fn spec_of(manifest: &PluginManifest) -> ProcessSpec {
    ProcessSpec::from_manifest(manifest, Some(&fixture_dir())).expect("spec")
}

/// A unique path in the temp directory.
pub(crate) fn temp_path(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    std::env::temp_dir().join(format!(
        "fluid-process-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// The pid a reference plugin wrote at start.
pub(super) fn pid_of(file: &Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(text) = std::fs::read_to_string(file)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        assert!(
            Instant::now() < deadline,
            "no pid file at {}",
            file.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// No process with this pid exists (a killed child is gone within a moment).
pub(super) fn assert_gone(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let alive = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !alive {
            return;
        }
        assert!(Instant::now() < deadline, "child {pid} is still running");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// What `tracing` wrote while a test ran.
#[derive(Clone, Default)]
pub(super) struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("log")).into_owned()
    }
}

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Logs of the current thread go to the returned sink until the guard drops. The tests run on a
/// current-thread runtime, so the calls under test and their stderr tasks log here.
pub(super) fn capture() -> (Captured, tracing::subscriber::DefaultGuard) {
    let sink = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(sink.clone())
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .finish();
    (sink, tracing::subscriber::set_default(subscriber))
}
