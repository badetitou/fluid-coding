//! Test doubles for the AI review: a scripted agent behind the real `AgentPort`, and a small git
//! project with uncommitted changes. No real agent runs in any test.

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use fluid_core::{AgentPort, AgentRequest, AgentResponse, PluginError, PluginManifest, TrustMode};

/// What the scripted agent does when asked.
#[derive(Clone)]
pub(super) enum Script {
    /// Answers with this text as its one message.
    Answer(String),
    /// Never answers, like an agent that hangs.
    Hang,
    /// Fails the turn.
    Fail(String),
    /// Waits for the signal, then answers with this text.
    Gated(Arc<tokio::sync::Notify>, String),
}

pub(super) struct Scripted {
    script: Mutex<Script>,
    pub(super) calls: AtomicUsize,
    pub(super) requests: Mutex<Vec<AgentRequest>>,
}

impl Scripted {
    pub(super) fn new(script: Script) -> Arc<Self> {
        Arc::new(Self {
            script: Mutex::new(script),
            calls: AtomicUsize::new(0),
            requests: Mutex::default(),
        })
    }

    pub(super) fn answering(text: &str) -> Arc<Self> {
        Self::new(Script::Answer(text.into()))
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    pub(super) fn last_request(&self) -> AgentRequest {
        self.requests
            .lock()
            .expect("requests")
            .last()
            .cloned()
            .expect("the agent was asked")
    }
}

impl AgentPort for Scripted {
    fn manifest(&self) -> PluginManifest {
        crate::agents::FakeAgent.manifest()
    }

    fn run<'a>(
        &'a self,
        request: &'a AgentRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<AgentResponse, PluginError>> + Send + 'a>,
    > {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.requests
                .lock()
                .expect("requests")
                .push(request.clone());
            let script = self.script.lock().expect("script").clone();
            match script {
                Script::Hang => std::future::pending().await,
                Script::Fail(why) => Err(PluginError::new("fake", why)),
                Script::Gated(gate, text) => {
                    gate.notified().await;
                    Ok(AgentResponse {
                        agent: "fake".into(),
                        session: "s".into(),
                        patches: Vec::new(),
                        messages: vec![text],
                        narrative: None,
                    })
                }
                Script::Answer(text) => Ok(AgentResponse {
                    agent: "fake".into(),
                    session: "s".into(),
                    patches: Vec::new(),
                    messages: vec![text],
                    narrative: None,
                }),
            }
        })
    }
}

/// The trust and the cwd contract of the run: read-only, no patches, nothing to attach.
pub(super) fn assert_read_only(request: &AgentRequest) {
    assert_eq!(request.trust, TrustMode::Task, "the most restrictive trust");
    assert!(request.attachments.is_empty() && request.model.is_none());
}

/// A configured project in a git repo: `src/lib.rs` is committed, then edited and extended, uncommitted.
/// New-side lines of `src/lib.rs` in the diff: 1 (context), 2 (added), 3 (context), 4 (added).
pub(super) fn project(settings: serde_json::Value) -> PathBuf {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "fluid-ai-review-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(path.join(".fluid-coding")).expect("config dir");
    fs::create_dir_all(path.join("src")).expect("src");
    let manifest = serde_json::json!({
        "version": 1, "id": "ai-review-one", "name": "AI review",
        "repos": [{ "key": "app", "path": "." }], "settings": settings,
    });
    fs::write(
        path.join(".fluid-coding/project.json"),
        manifest.to_string(),
    )
    .expect("manifest");
    fs::write(path.join("src/lib.rs"), "fn a() {}\nfn b() {}\nfn c() {}\n").expect("source");
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .expect("git");
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "src/lib.rs"]);
    git(&["commit", "-q", "-m", "base"]);
    fs::write(
        path.join("src/lib.rs"),
        "fn a() {}\nfn b() { todo!() }\nfn c() {}\nfn d() {}\n",
    )
    .expect("edit");
    path
}

/// The answer an agent would give for [`project`]: one grounded finding.
pub(super) fn good_answer() -> String {
    r#"Here is my review:
```json
{"findings":[{"rule":"correctness","path":"src/lib.rs","line":2,"side":"new","message":"todo!() panics at runtime.","confidence":"high"}]}
```"#
        .into()
}
