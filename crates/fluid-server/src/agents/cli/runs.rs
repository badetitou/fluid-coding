//! Agent runs in flight, keyed by conversation id, so the user can stop one from the dock. A run
//! registers its child process while it lives; stopping kills that process and the run settles as
//! failed. The registry is process-wide because one server process owns every run.

use std::{
    collections::HashMap,
    io,
    process::{Child, Command, ExitStatus},
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// How often a run checks whether its child has exited. Short enough that a stop settles at once.
const WAIT_POLL: Duration = Duration::from_millis(50);

/// A child process one run is waiting on, and whether the user stopped it.
#[derive(Debug)]
struct ActiveRun {
    child: Mutex<Child>,
    /// The child leads its own process group (see `execute`), so a stop can end the tools it started too.
    pid: u32,
    stopped: AtomicBool,
}

/// Kills every process in the group led by `pid`, so a tool the CLI started cannot keep its output
/// pipe open after the CLI is stopped. Returns false when the group could not be signalled.
fn kill_group(pid: u32) -> bool {
    if cfg!(unix) {
        Command::new("kill")
            .args(["-KILL", "--", &format!("-{pid}")])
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
pub(super) struct RunHandle {
    run: Arc<ActiveRun>,
    key: Option<String>,
}

impl RunHandle {
    /// Registers `child` under `conversation_id` when the run has one; a run without an id cannot be stopped.
    pub(super) fn start(conversation_id: Option<&str>, child: Child) -> Self {
        let run = Arc::new(ActiveRun {
            pid: child.id(),
            child: Mutex::new(child),
            stopped: AtomicBool::new(false),
        });
        let key = conversation_id.map(str::to_string);
        if let Some(key) = &key {
            registry().insert(key.clone(), Arc::clone(&run));
        }
        Self { run, key }
    }

    /// Locks the child only for the call: the pipes are taken here, and a stop never waits behind a wait.
    pub(super) fn child(&self) -> MutexGuard<'_, Child> {
        self.run
            .child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn was_stopped(&self) -> bool {
        self.run.stopped.load(Ordering::SeqCst)
    }

    /// Ends the run's process group, as a stop does: used when the run is over and its tools must go too.
    pub(super) fn terminate(&self) {
        if !kill_group(self.run.pid) {
            let _ = self.child().kill();
        }
    }

    /// Waits for the process to exit without holding the child lock, so a stop can still reach it.
    pub(super) fn wait(&self) -> io::Result<ExitStatus> {
        loop {
            if let Some(status) = self.child().try_wait()? {
                return Ok(status);
            }
            thread::sleep(WAIT_POLL);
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
    let run = registry().get(conversation_id).cloned();
    let Some(run) = run else { return false };
    run.stopped.store(true, Ordering::SeqCst);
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

/// Whether any agent CLI run is currently in flight anywhere in this server process.
pub(crate) fn has_active_runs() -> bool {
    !registry().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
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
