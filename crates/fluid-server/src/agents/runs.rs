//! Agent runs in flight, keyed by conversation id, so the user can stop one from the dock. A run
//! registers its child process while it lives; stopping kills that process and the run settles as
//! failed. The registry is process-wide because one server process owns every run.

use std::{
    collections::HashMap,
    process::{Child, Command},
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// The failure recorded when the user stops a run; the transcript shows it as the run's outcome.
pub(crate) const STOPPED_BY_USER: &str = "Run stopped by the user.";

/// A child process one run is waiting on, and whether the user stopped it.
#[derive(Debug)]
struct ActiveRun {
    child: Mutex<Child>,
    /// The child leads its own process group (see `execute`), so a stop can end the tools it started too.
    pid: u32,
    stopped: AtomicBool,
    /// Asks the agent to wind down before the kill (ACP `session/cancel`); taken by the first stop.
    cancel: Mutex<Option<CancelHook>>,
}

/// How long an agent that was asked to cancel gets before its process group is killed anyway.
const CANCEL_GRACE: Duration = Duration::from_millis(1500);

struct CancelHook(Box<dyn Fn() + Send + Sync>);

impl std::fmt::Debug for CancelHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CancelHook")
    }
}

/// Kills every process in the group led by `pid`, so a tool the CLI started cannot keep its output
/// pipe open after the CLI is stopped. Returns false when the group could not be signalled.
fn kill_group(pid: u32) -> bool {
    if cfg!(unix) {
        Command::new("kill")
            .args(["-KILL", "--", &format!("-{pid}")])
            // An empty group (the process already exited) is not worth a line on stderr.
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    } else {
        false
    }
}

static ACTIVE: LazyLock<Mutex<HashMap<String, Arc<ActiveRun>>>> = LazyLock::new(Mutex::default);

fn registry() -> MutexGuard<'static, HashMap<String, Arc<ActiveRun>>> {
    ACTIVE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Owns one run's child process. Dropping it unregisters the run, so a finished run cannot be stopped.
#[derive(Debug)]
pub(crate) struct RunHandle {
    run: Arc<ActiveRun>,
    key: Option<String>,
}

impl RunHandle {
    /// Registers `child` under `conversation_id` when the run has one; a run without an id cannot be stopped.
    pub(crate) fn start(conversation_id: Option<&str>, child: Child) -> Self {
        let run = Arc::new(ActiveRun {
            pid: child.id(),
            child: Mutex::new(child),
            stopped: AtomicBool::new(false),
            cancel: Mutex::new(None),
        });
        let key = conversation_id.map(str::to_string);
        if let Some(key) = &key {
            registry().insert(key.clone(), Arc::clone(&run));
        }
        Self { run, key }
    }

    /// Registers what a stop does before it kills: the agent gets `CANCEL_GRACE` to end its turn.
    pub(crate) fn on_stop(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self
            .run
            .cancel
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(CancelHook(Box::new(hook)));
    }

    /// Locks the child only for the call: the pipes are taken here, and a stop never waits behind a wait.
    pub(crate) fn child(&self) -> MutexGuard<'_, Child> {
        self.run
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn was_stopped(&self) -> bool {
        self.run.stopped.load(Ordering::SeqCst)
    }

    /// Ends the run's process group, as a stop does: used when the run is over and its tools must go too.
    pub(crate) fn terminate(&self) {
        if !kill_group(self.run.pid) {
            let _ = self.child().kill();
        }
    }
}

impl Drop for RunHandle {
    fn drop(&mut self) {
        let Some(key) = &self.key else { return };
        let mut runs = registry();
        if runs
            .get(key)
            .is_some_and(|active| Arc::ptr_eq(active, &self.run))
        {
            runs.remove(key);
        }
    }
}

/// Stops the run in flight for `conversation_id`. Returns false when no such run is in flight.
pub(crate) fn stop_run(conversation_id: &str) -> bool {
    // A team lead's active member goes first (ADR-0054), then the lead.
    super::team::stop_children(conversation_id);
    let run = registry().get(conversation_id).cloned();
    let Some(run) = run else { return false };
    run.stopped.store(true, Ordering::SeqCst);
    let hook = run
        .cancel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(hook) = hook {
        (hook.0)();
        // The run normally ends on its own once the agent answers the cancel; this is the backstop.
        thread::spawn(move || {
            thread::sleep(CANCEL_GRACE);
            kill_if_running(&run);
        });
        return true;
    }
    // A process that already exited cannot be killed; its run settles from its own exit status.
    if !kill_group(run.pid) {
        let _ = run
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .kill();
    }
    true
}

fn kill_if_running(run: &ActiveRun) {
    let running = matches!(
        run.child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .try_wait(),
        Ok(None)
    );
    if running && !kill_group(run.pid) {
        let _ = run
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .kill();
    }
}

/// Whether any agent CLI run is currently in flight anywhere in this server process.
pub(crate) fn has_active_runs() -> bool {
    !registry().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    impl RunHandle {
        fn wait(&self) -> std::io::Result<std::process::ExitStatus> {
            loop {
                if let Some(status) = self.child().try_wait()? {
                    return Ok(status);
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
    use std::process::{Command, Stdio};

    fn sleeper() -> Child {
        Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("sleep starts")
    }

    #[test]
    fn stopping_a_registered_run_kills_its_process() {
        let handle = RunHandle::start(Some("chat-stop-test-kill"), sleeper());
        // Test-only: a plain child is not a group leader, so the group kill fails and the child is killed.
        assert!(stop_run("chat-stop-test-kill"));
        let status = handle.wait().expect("wait");
        assert!(!status.success());
        assert!(handle.was_stopped());
    }

    #[test]
    fn a_finished_run_is_no_longer_registered() {
        let handle = RunHandle::start(Some("chat-stop-test-finished"), sleeper());
        let _ = handle.child().kill();
        let _ = handle.wait();
        drop(handle);
        assert!(!stop_run("chat-stop-test-finished"));
    }

    #[test]
    fn a_run_without_a_conversation_id_cannot_be_stopped() {
        let handle = RunHandle::start(None, sleeper());
        assert!(!stop_run(""));
        assert!(!handle.was_stopped());
        let _ = handle.child().kill();
        let _ = handle.wait();
    }
}
