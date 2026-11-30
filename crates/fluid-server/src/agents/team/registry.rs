//! The team runs in flight. A team run registers its id, its token and what a delegated member
//! inherits from the lead; the entry lives exactly as long as the lead's run (`RunGuard`).

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use aws_lc_rs::{constant_time, rand};
use fluid_core::{AgentProgress, Team, TrustMode};

use crate::agents::{access::Workdir, runs};

use super::correlate::Observed;

/// How long a delegation waits for the lead's matching tool call before it nests under a synthetic one.
pub(crate) const CLAIM_WAIT: Duration = Duration::from_millis(1500);

/// What the lead's run needs to register (ADR-0055).
pub(crate) struct NewTeamRun {
    pub(crate) team: Team,
    pub(crate) workdir: Option<Workdir>,
    pub(crate) trust: TrustMode,
    pub(crate) conversation_id: Option<String>,
    pub(crate) task_key: String,
    pub(crate) progress: Option<Arc<dyn AgentProgress>>,
    /// Loopback URL of this server, as the bridge reaches it.
    pub(crate) server_url: String,
    /// See `CLAIM_WAIT`; tests shorten it.
    pub(crate) claim_wait: Duration,
}

/// One team run: the state a delegated member inherits, and the delegation bookkeeping.
pub(crate) struct TeamRun {
    pub(crate) id: String,
    token: String,
    pub(crate) team: Team,
    pub(crate) workdir: Option<Workdir>,
    pub(crate) trust: TrustMode,
    pub(crate) conversation_id: Option<String>,
    pub(crate) task_key: String,
    /// The lead's progress sink: a member's events reach it as `Nested`.
    pub(crate) progress: Option<Arc<dyn AgentProgress>>,
    server_url: String,
    /// Held while a member runs, so a second `delegate` waits (members share the worktree).
    pub(super) gate: tokio::sync::Mutex<()>,
    /// Registry key of the member running now, for the stop cascade.
    pub(super) child: Mutex<Option<String>>,
    stopped: AtomicBool,
    pub(super) calls: Mutex<Vec<Observed>>,
    pub(super) claim_wait: Duration,
    pub(super) synthetic: AtomicU64,
    members_started: AtomicU64,
}

/// How the ACP adapter declares fluid's MCP server in `session/new`; plain data, no ACP types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BridgeSpec {
    pub(crate) command: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(String, String)>,
}

static RUNS: LazyLock<Mutex<HashMap<String, Arc<TeamRun>>>> = LazyLock::new(Mutex::default);

fn runs_map() -> MutexGuard<'static, HashMap<String, Arc<TeamRun>>> {
    RUNS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn random_hex(bytes: usize) -> Result<String, String> {
    let mut buffer = vec![0u8; bytes];
    rand::fill(&mut buffer).map_err(|_| "system random source failed".to_string())?;
    Ok(buffer.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Unregisters the run when dropped, so a settled or stopped lead can no longer delegate.
pub(crate) struct RunGuard(pub(crate) Arc<TeamRun>);

impl Drop for RunGuard {
    fn drop(&mut self) {
        runs_map().remove(&self.0.id);
    }
}

pub(crate) fn register(new: NewTeamRun) -> Result<RunGuard, String> {
    let run = Arc::new(TeamRun {
        id: format!("team-{}", random_hex(8)?),
        token: random_hex(32)?,
        team: new.team,
        workdir: new.workdir,
        trust: new.trust,
        conversation_id: new.conversation_id,
        task_key: new.task_key,
        progress: new.progress,
        server_url: new.server_url,
        gate: tokio::sync::Mutex::new(()),
        child: Mutex::new(None),
        stopped: AtomicBool::new(false),
        calls: Mutex::new(Vec::new()),
        claim_wait: new.claim_wait,
        synthetic: AtomicU64::new(0),
        members_started: AtomicU64::new(0),
    });
    runs_map().insert(run.id.clone(), Arc::clone(&run));
    Ok(RunGuard(run))
}

/// Names the executable that runs `mcp ...`, for a host whose own binary has no such subcommand (a
/// test binary, an embedding). Unset, the running executable is the bridge (`fluid-server`,
/// `fluid-coding`).
pub(crate) const BRIDGE_BIN_ENV: &str = "FLUID_MCP_BIN";

pub(crate) fn bridge_executable(
    configured: Option<std::ffi::OsString>,
) -> Result<std::path::PathBuf, String> {
    match configured.filter(|value| !value.is_empty()) {
        Some(path) => {
            let path = std::path::PathBuf::from(path);
            if path.is_file() {
                Ok(path)
            } else {
                Err(format!(
                    "{BRIDGE_BIN_ENV} names `{}`, which is not a file",
                    path.display()
                ))
            }
        }
        None => std::env::current_exe().map_err(|error| {
            format!("cannot locate the fluid executable for the MCP bridge: {error}")
        }),
    }
}

pub(crate) fn lookup(run_id: &str) -> Option<Arc<TeamRun>> {
    runs_map().get(run_id).cloned()
}

impl TeamRun {
    /// Compares the presented bearer token with the run's, in constant time.
    pub(crate) fn token_matches(&self, presented: &str) -> bool {
        constant_time::verify_slices_are_equal(self.token.as_bytes(), presented.as_bytes()).is_ok()
    }

    /// `<exe> mcp --server <url> --run <id>` with the token in the environment, never in argv.
    pub(crate) fn bridge(&self) -> Result<BridgeSpec, String> {
        let command = bridge_executable(std::env::var_os(BRIDGE_BIN_ENV))?;
        Ok(BridgeSpec {
            command,
            args: vec![
                "mcp".into(),
                "--server".into(),
                self.server_url.clone(),
                "--run".into(),
                self.id.clone(),
            ],
            env: vec![("FLUID_MCP_TOKEN".into(), self.token.clone())],
        })
    }

    pub(crate) fn was_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Registry key for the next member's process, unique within the run.
    pub(super) fn next_child_key(&self) -> String {
        let number = self.members_started.fetch_add(1, Ordering::SeqCst);
        format!("team:{}:{number}", self.id)
    }

    pub(super) fn set_child(&self, key: Option<String>) {
        *self.child.lock().unwrap_or_else(PoisonError::into_inner) = key;
    }

    fn child_key(&self) -> Option<String> {
        self.child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Refuses new members and cancels the one running. A member that has not registered its process
    /// yet is retried for a moment, so a stop is never lost to that gap.
    fn stop(self: &Arc<Self>) {
        self.stopped.store(true, Ordering::SeqCst);
        let Some(key) = self.child_key() else { return };
        if runs::stop_run(&key) {
            return;
        }
        let run = Arc::clone(self);
        std::thread::spawn(move || {
            for _ in 0..100 {
                std::thread::sleep(Duration::from_millis(20));
                if run.child_key().as_deref() != Some(key.as_str()) || runs::stop_run(&key) {
                    return;
                }
            }
        });
    }
}

/// Stops the member running for the lead of `conversation_id`, if any. `runs::stop_run` calls this
/// before it stops the lead itself (ADR-0055: the child first, then the lead).
pub(crate) fn stop_children(conversation_id: &str) {
    let found: Vec<Arc<TeamRun>> = runs_map()
        .values()
        .filter(|run| run.conversation_id.as_deref() == Some(conversation_id))
        .cloned()
        .collect();
    for run in found {
        run.stop();
    }
}

/// The run id and token of the team run for a conversation: what the bridge would present.
#[cfg(test)]
pub(crate) fn credentials_for(conversation_id: &str) -> Option<(String, String)> {
    runs_map()
        .values()
        .find(|run| run.conversation_id.as_deref() == Some(conversation_id))
        .map(|run| (run.id.clone(), run.token.clone()))
}
