//! Std-only HTTP mock: one canned response per connection, no external test server or network.

use std::{
    io::{BufRead, BufReader, Write},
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

pub(crate) struct MockServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<(String, String)>>>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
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
            .map(|(path, _)| path.clone())
            .collect()
    }

    pub(crate) fn authorizations(&self) -> Vec<String> {
        self.seen
            .lock()
            .expect("request log")
            .iter()
            .map(|(_, authorization)| authorization.clone())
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
    requests: &Arc<Mutex<Vec<(String, String)>>>,
) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(clone) => clone,
        Err(_) => return,
    });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or_default() == 0 {
        return;
    }
    let mut authorization = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or_default() == 0 || line == "\r\n" {
            break;
        }
        if line.to_ascii_lowercase().starts_with("authorization:") {
            authorization = line["authorization:".len()..].trim().to_string();
        }
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .to_string();
    requests
        .lock()
        .expect("request log")
        .push((path.clone(), authorization));

    let (status, body) = response(kind, &path);
    let head = format!(
        "HTTP/1.1 {status} STATUS\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn response(kind: ForgeKind, path: &str) -> (u16, String) {
    let fixture: Value = serde_json::from_str(match kind {
        ForgeKind::GitHub => GITHUB_JSON,
        ForgeKind::GitLab => GITLAB_JSON,
    })
    .expect("valid fixture");
    let route = path.split('?').next().unwrap_or(path);
    let key = match (kind, route) {
        (ForgeKind::GitHub, "/api/v3/user/repos") => "repos",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls") => "pulls",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/8") => "pull8",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/9") => "pull9",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/8/files") => "files8",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/9/files") => "files9",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/8/commits") => "commits8",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/pulls/9/commits") => "commits9",
        (ForgeKind::GitHub, "/api/v3/repos/badetitou/fluid/commits/abc123def/check-runs") => {
            "checkRuns8"
        }
        (ForgeKind::GitLab, "/api/v4/projects") => "projects",
        (ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests") => "mrs",
        (ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12") => "mr12",
        (ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12/changes") => {
            "changes12"
        }
        (ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12/commits") => {
            "commits12"
        }
        (ForgeKind::GitLab, "/api/v4/projects/group%2Fproj/merge_requests/12/statuses") => {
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
