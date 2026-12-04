//! Std-only HTTP mock: one canned response per connection, no external test server or network.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use fluid_core::ForgeKind;
use serde_json::Value;

const GITHUB_JSON: &str = include_str!("fixtures/github.json");
const GITLAB_JSON: &str = include_str!("fixtures/gitlab.json");

#[derive(Clone)]
struct SeenRequest {
    method: String,
    path: String,
    authorization: String,
    body: Value,
}

pub(crate) struct MockServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<SeenRequest>>>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    pub(crate) fn github() -> Self {
        Self::start(ForgeKind::GitHub)
    }

    pub(crate) fn gitlab() -> Self {
        Self::start(ForgeKind::GitLab)
    }

    pub(crate) fn start(kind: ForgeKind) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let address = listener.local_addr().expect("mock address");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let flag = stop.clone();
        let requests = seen.clone();
        let handle = thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        // The listener is nonblocking so the loop can poll `stop`, but the accepted
                        // socket must block: `read_line` otherwise races with reqwest sending the
                        // request and can return before any header arrives.
                        stream.set_nonblocking(false).expect("blocking mock stream");
                        serve(stream, kind, &requests)
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base_url: format!("http://{address}"),
            stop,
            seen,
            handle: Some(handle),
        }
    }

    pub(crate) fn base_url(&self) -> &str {
        &self.base_url
    }

    pub(crate) fn paths(&self) -> Vec<String> {
        self.seen
            .lock()
            .expect("request log")
            .iter()
            .map(|request| request.path.clone())
            .collect()
    }

    pub(crate) fn authorizations(&self) -> Vec<String> {
        self.seen
            .lock()
            .expect("request log")
            .iter()
            .map(|request| request.authorization.clone())
            .collect()
    }

    /// JSON bodies of write requests (POST, PATCH, PUT), paired with their path, in arrival order.
    pub(crate) fn writes(&self) -> Vec<(String, Value)> {
        self.seen
            .lock()
            .expect("request log")
            .iter()
            .filter(|request| matches!(request.method.as_str(), "POST" | "PATCH" | "PUT"))
            .map(|request| (request.path.clone(), request.body.clone()))
            .collect()
    }

    pub(crate) fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn serve(
    mut stream: std::net::TcpStream,
    kind: ForgeKind,
    requests: &Arc<Mutex<Vec<SeenRequest>>>,
) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(clone) => clone,
        Err(_) => return,
    });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or_default() == 0 {
        return;
    }
    let mut words = request_line.split_whitespace();
    let method = words.next().unwrap_or("GET").to_string();
    let path = words.next().unwrap_or("/").to_string();
    let mut authorization = String::new();
    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or_default() == 0 || line == "\r\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("authorization:") {
            authorization = line["authorization:".len()..].trim().to_string();
        } else if lower.starts_with("content-length:") {
            length = line["content-length:".len()..]
                .trim()
                .parse()
                .unwrap_or_default();
        }
    }
    let mut bytes = vec![0; length];
    let body = if length > 0 && reader.read_exact(&mut bytes).is_ok() {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    requests.lock().expect("request log").push(SeenRequest {
        method: method.clone(),
        path: path.clone(),
        authorization,
        body: body.clone(),
    });
    let body_json = body;

    let (status, body) = response(kind, &method, &path, &body_json);
    let head = format!(
        "HTTP/1.1 {status} STATUS\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn review_collection(kind: ForgeKind) -> &'static str {
    match kind {
        ForgeKind::GitHub => "/repos/badetitou/fluid/pulls",
        ForgeKind::GitLab => "/projects/group%2Fproj/merge_requests",
    }
}

fn response(kind: ForgeKind, method: &str, path: &str, body: &Value) -> (u16, String) {
    let fixture: Value = serde_json::from_str(match kind {
        ForgeKind::GitHub => GITHUB_JSON,
        ForgeKind::GitLab => GITLAB_JSON,
    })
    .expect("valid fixture");
    let route = path.split('?').next().unwrap_or(path);
    if method == "POST" && route.ends_with(review_collection(kind)) {
        // The pushed branch name picks the scenario: `dupe` already has a request, `denied` is refused.
        let head = body["head"].as_str().or(body["source_branch"].as_str());
        let (status, key) = match head {
            Some("dupe") => (
                if kind == ForgeKind::GitHub { 422 } else { 409 },
                "reviewExists",
            ),
            Some("denied") => (401, "badCredentials"),
            _ => (201, "createdReview"),
        };
        return (status, fixture[key].to_string());
    }
    let key = match (method, kind, route) {
        ("POST", ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/issues") => "createdIssue",
        ("POST", ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/issues/135/sub_issues") => {
            "createdIssue"
        }
        ("POST", ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/issues") => "createdIssue",
        (
            "PATCH",
            ForgeKind::GitHub,
            "/api/v3/repos/badetitou/fluid/issues/12" | "/api/v3/repos/badetitou/fluid/issues/77",
        ) => "createdIssue",
        ("PUT", ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/issues/3") => "createdIssue",
        ("GET", ForgeKind::GitHub, "/api/v3/user/repos") => "repos",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls") => "pulls",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/8") => "pull8",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/9") => "pull9",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/8/files") => "files8",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/9/files") => "files9",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/8/commits") => "commits8",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/9/commits") => "commits9",
        (_, ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/commits/abc123def/check-runs") => {
            "checkRuns8"
        }
        (_, ForgeKind::GitLab, "/api/v4/projects") => "projects",
        (_, ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests") => "mrs",
        (_, ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12") => "mr12",
        (_, ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12/changes") => {
            "changes12"
        }
        (_, ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12/commits") => {
            "commits12"
        }
        (_, ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12/statuses") => {
            "statuses12"
        }
        // Everything else is deliberately unavailable: the adapters must degrade optional data.
        _ => return (404, "{}".to_string()),
    };
    match fixture.get(key) {
        Some(value) => (200, value.to_string()),
        None => (404, "{}".to_string()),
    }
}
