//! How a manifest says to run a WASM plugin: `entry` (the `.wasm` file, inside the plugin directory)
//! and, in `config`, the limits of one call.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use fluid_core::{ESCAPES_PLUGIN_DIR, PluginManifest, escapes_plugin_dir};

use crate::agents::{LINK_ESCAPES_PLUGIN_DIR, escapes_through_link};

const DEFAULT_FUEL: u64 = 2_000_000_000;
const MAX_FUEL: u64 = 100_000_000_000;
const DEFAULT_MEMORY: usize = 256 * 1024 * 1024;
const MIN_MEMORY: usize = 1024 * 1024;
const MAX_MEMORY: usize = 2 * 1024 * 1024 * 1024;
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const MIN_TIMEOUT_MS: u64 = 50;
const MAX_TIMEOUT_MS: u64 = 600_000;
const DEFAULT_MAX_INPUT: usize = 64 * 1024 * 1024;
const DEFAULT_MAX_OUTPUT: usize = 8 * 1024 * 1024;
const MIN_IO: usize = 1024;
const MAX_IO: usize = 256 * 1024 * 1024;
/// The module file itself is capped: a larger one is refused before it is read.
pub(crate) const MAX_MODULE_BYTES: u64 = 32 * 1024 * 1024;
/// The longest the registry build waits for a module to answer `initialize` and `analysis/results`.
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(5);

/// What one call may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WasmLimits {
    /// Instructions (wasmtime fuel).
    pub(crate) fuel: u64,
    /// Bytes of linear memory.
    pub(crate) memory: usize,
    /// Wall-clock deadline.
    pub(crate) timeout: Duration,
    pub(crate) max_input: usize,
    pub(crate) max_output: usize,
}

fn number(config: &serde_json::Value, key: &str) -> Option<u64> {
    config.get(key).and_then(serde_json::Value::as_u64)
}

fn size(config: &serde_json::Value, key: &str, default: usize, min: usize, max: usize) -> usize {
    number(config, key)
        .and_then(|bytes| usize::try_from(bytes).ok())
        .unwrap_or(default)
        .clamp(min, max)
}

impl WasmLimits {
    /// `config.fuel`, `maxMemoryBytes`, `timeoutMs`, `maxInputBytes`, `maxOutputBytes`, each clamped.
    pub(crate) fn from_config(config: &serde_json::Value) -> Self {
        let timeout = number(config, "timeoutMs")
            .unwrap_or(DEFAULT_TIMEOUT_MS)
            .clamp(MIN_TIMEOUT_MS, MAX_TIMEOUT_MS);
        Self {
            fuel: number(config, "fuel")
                .unwrap_or(DEFAULT_FUEL)
                .clamp(1, MAX_FUEL),
            memory: size(
                config,
                "maxMemoryBytes",
                DEFAULT_MEMORY,
                MIN_MEMORY,
                MAX_MEMORY,
            ),
            timeout: Duration::from_millis(timeout),
            max_input: size(config, "maxInputBytes", DEFAULT_MAX_INPUT, MIN_IO, MAX_IO),
            max_output: size(config, "maxOutputBytes", DEFAULT_MAX_OUTPUT, MIN_IO, MAX_IO),
        }
    }

    /// The same limits with the short deadline discovery runs under.
    pub(crate) fn probe(&self) -> Self {
        Self {
            timeout: self.timeout.min(DISCOVERY_TIMEOUT),
            ..self.clone()
        }
    }
}

/// An installed `wasm` Analysis plugin, ready to be compiled.
#[derive(Debug, Clone)]
pub(crate) struct WasmSpec {
    pub(crate) id: String,
    pub(crate) path: PathBuf,
    pub(crate) limits: WasmLimits,
}

impl WasmSpec {
    /// `Err` is the reason the plugin stays listed, unbound.
    pub(crate) fn from_manifest(
        manifest: &PluginManifest,
        plugin_dir: Option<&Path>,
    ) -> Result<Self, String> {
        let entry = manifest.entry.trim();
        if entry.is_empty() {
            return Err(
                "a wasm plugin needs an `entry`: its .wasm file in the plugin directory".into(),
            );
        }
        if !entry.to_ascii_lowercase().ends_with(".wasm") || entry.contains(char::is_whitespace) {
            return Err(format!(
                "its entry `{entry}` is not a `.wasm` path without spaces"
            ));
        }
        if Path::new(entry).is_absolute() || escapes_plugin_dir(entry) {
            return Err(ESCAPES_PLUGIN_DIR.to_string());
        }
        let dir =
            plugin_dir.ok_or_else(|| "it has no plugin directory to load from".to_string())?;
        // The shared link check looks at paths with a `/`: name a bare file the same way.
        let relative = if entry.contains('/') {
            entry.to_string()
        } else {
            format!("./{entry}")
        };
        if escapes_through_link(&relative, Some(dir)) {
            return Err(LINK_ESCAPES_PLUGIN_DIR.replace("its command", "its entry"));
        }
        let config = manifest.config.clone().unwrap_or_default();
        Ok(Self {
            id: manifest.id.clone(),
            path: dir.join(entry),
            limits: WasmLimits::from_config(&config),
        })
    }
}
