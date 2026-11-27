//! Process-local telemetry environment for spawned agent CLIs. No global config file is touched.

use std::{
    collections::BTreeMap,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::settings::GeneralSettings;

pub(crate) const DEFAULT_PORT: u16 = 4200;
/// Resource attribute every exported span carries, so the receiver files it under the chat that
/// started the run whatever ids the provider uses for its own sessions.
pub(crate) const CONVERSATION_ATTRIBUTE: &str = "fluid.conversation.id";

/// The CLI sets `FLUID_OTLP_PORT` after it binds the loopback listener; `fluid-server` uses
/// `FLUID_ADDR`. A missing or malformed value falls back to the documented default port.
pub(crate) fn endpoint_port() -> u16 {
    std::env::var("FLUID_OTLP_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .or_else(|| {
            std::env::var("FLUID_ADDR").ok().and_then(|address| {
                address
                    .rsplit(':')
                    .next()
                    .and_then(|port| port.parse().ok())
            })
        })
        .unwrap_or(DEFAULT_PORT)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunTelemetry {
    pub(crate) enabled: bool,
    pub(crate) capture_content: bool,
    pub(crate) port: u16,
    pub(crate) traceparent: String,
    /// The chat this run belongs to; set per run, since one agent serves many conversations.
    pub(crate) conversation: Option<String>,
}

impl RunTelemetry {
    pub(crate) fn new(settings: &GeneralSettings, port: u16, seed: &str) -> Self {
        Self {
            enabled: settings.session_tracing,
            capture_content: settings.capture_gen_ai_content,
            port,
            traceparent: traceparent(seed),
            conversation: None,
        }
    }

    pub(crate) fn disabled() -> Self {
        Self {
            enabled: false,
            capture_content: false,
            port: DEFAULT_PORT,
            traceparent: traceparent("disabled"),
            conversation: None,
        }
    }

    /// Pure so the exact spawn environment can be asserted without starting a process.
    pub(crate) fn env(&self, provider_id: &str) -> BTreeMap<String, String> {
        let mut env = BTreeMap::new();
        if !self.enabled {
            return env;
        }
        env.insert("CLAUDE_CODE_ENABLE_TELEMETRY".into(), "1".into());
        env.insert("CLAUDE_CODE_ENHANCED_TELEMETRY_BETA".into(), "1".into());
        env.insert("OTEL_EXPORTER_OTLP_ENDPOINT".into(), endpoint(self.port));
        env.insert(
            "OTEL_EXPORTER_OTLP_TRACES_PROTOCOL".into(),
            "http/json".into(),
        );
        env.insert("OTEL_TRACES_EXPORTER".into(), "otlp".into());
        if let Some(conversation) = self
            .conversation
            .as_deref()
            .map(crate::session_traces::safe_id)
        {
            if !conversation.is_empty() {
                env.insert(
                    "OTEL_RESOURCE_ATTRIBUTES".into(),
                    format!("{CONVERSATION_ATTRIBUTE}={conversation}"),
                );
            }
        }
        if provider_id.eq_ignore_ascii_case("opencode") {
            env.insert("OPENCODE_EXPERIMENTAL_OTEL".into(), "1".into());
            env.insert("OPENCODE_TRACEPARENT".into(), self.traceparent.clone());
        }
        // Content flags are absent, not false: a provider must not capture prompts unless asked.
        if self.capture_content {
            env.insert("OTEL_LOG_USER_PROMPTS".into(), "1".into());
            env.insert("OTEL_LOG_TOOL_DETAILS".into(), "1".into());
            env.insert("OTEL_LOG_TOOL_CONTENT".into(), "1".into());
        }
        env
    }

    /// The same settings for one run of `conversation`.
    pub(crate) fn for_conversation(&self, conversation: Option<&str>) -> Self {
        Self {
            conversation: conversation.map(str::to_string),
            ..self.clone()
        }
    }

    /// Flags a traced run needs. `opencode run` otherwise hands the prompt to the desktop app's
    /// background service, which never saw this environment and exports nothing; `--standalone`
    /// keeps the run in a private server that inherits it. `ollama run` exports no spans at all, so
    /// `--verbose` makes it print token counts the run reports as usage instead.
    pub(crate) fn args(&self, provider_id: &str, argv: &[String]) -> Vec<String> {
        let mut out = argv.to_vec();
        if !self.enabled {
            return out;
        }
        let flag = match provider_id {
            "opencode" => "--standalone",
            "ollama" => "--verbose",
            _ => return out,
        };
        let has = |name: &str| {
            out.iter()
                .any(|arg| arg == name || arg.starts_with(&format!("{name}=")))
        };
        if has(flag) || (flag == "--standalone" && has("--server")) {
            return out;
        }
        if let Some(position) = out.iter().position(|arg| arg == "run") {
            out.insert(position + 1, flag.to_string());
        }
        out
    }

    pub(crate) fn apply(&self, command: &mut Command, provider_id: &str) {
        for (key, value) in self.env(provider_id) {
            command.env(key, value);
        }
    }
}

/// OTLP/HTTP exporters append `/v1/traces` to the base endpoint, so the base must end with the
/// route prefix the server mounts (`/_telemetry/v1/traces`), not the bare origin.
fn endpoint(port: u16) -> String {
    format!("http://127.0.0.1:{port}/_telemetry")
}

/// W3C `traceparent`: version, a 32-hex trace id and a 16-hex span id. Time and pid keep runs
/// distinct without a random dependency in the server; the seed ties it to a conversation.
pub(crate) fn traceparent(seed: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let pid = std::process::id() as u64;
    let hash = fnv1a(seed.as_bytes()) as u32;
    let span_tail = nanos as u32;
    format!("00-{nanos:016x}{pid:08x}{hash:08x}-{hash:08x}{span_tail:08x}-01")
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3)
    })
}
