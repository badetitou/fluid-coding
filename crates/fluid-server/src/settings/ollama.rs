//! Reads the models installed on the user's Ollama daemon. This is an I/O adapter: the settings
//! model stays pure and receives the resulting catalog.

use std::time::Duration;

use serde::Deserialize;

/// Local daemon default; `OLLAMA_HOST` can point at another host.
pub(crate) const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434";
/// Tests use a port that cannot have a daemon, so no request depends on the developer's machine.
#[cfg(test)]
pub(crate) const TEST_BASE_URL: &str = "http://127.0.0.1:1";
const MAX_MODELS: usize = 100;
const MAX_NAME_LEN: usize = 160;

#[derive(Debug, Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<Tag>,
}

#[derive(Debug, Deserialize)]
struct Tag {
    name: String,
}

pub(crate) fn base_url_from_env() -> String {
    normalize_base_url(
        &std::env::var("OLLAMA_HOST")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
    )
}

/// Accepts a bare `host:port` as well as an explicit HTTP URL, without evaluating a shell string.
pub(crate) fn normalize_base_url(value: &str) -> String {
    let trimmed = value.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    }
}

/// Installed model names, deduplicated and sorted so the first proposal is stable.
pub(crate) fn normalize_models(names: Vec<String>) -> Vec<String> {
    let mut models: Vec<String> = names
        .into_iter()
        .filter(|name| is_valid_name(name))
        .collect();
    models.sort();
    models.dedup();
    models.truncate(MAX_MODELS);
    models
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_LEN
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '/' | '-'))
}

pub(crate) async fn installed_models(base_url: &str) -> Result<Vec<String>, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|error| error.to_string())?;
    let url = format!("{}/api/tags", normalize_base_url(base_url));
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|error| format!("cannot reach Ollama at {url}: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("Ollama at {url} returned {}", response.status()));
    }
    let tags: TagsResponse = response
        .json()
        .await
        .map_err(|error| format!("invalid Ollama model list from {url}: {error}"))?;
    Ok(normalize_models(
        tags.models.into_iter().map(|tag| tag.name).collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_accepts_a_bare_host_and_keeps_an_explicit_scheme() {
        assert_eq!(
            normalize_base_url(" localhost:11434/ "),
            "http://localhost:11434"
        );
        assert_eq!(
            normalize_base_url("http://127.0.0.1:11434/"),
            "http://127.0.0.1:11434"
        );
        assert_eq!(
            normalize_base_url("https://ollama.example"),
            "https://ollama.example"
        );
    }

    #[test]
    fn model_names_are_sorted_deduplicated_and_cannot_carry_shell_text() {
        assert_eq!(
            normalize_models(vec![
                "qwen2.5-coder:7b".into(),
                "llama3:latest".into(),
                "llama3:latest".into(),
                "bad name".into(),
                "x;rm -rf /".into(),
                "".into(),
            ]),
            ["llama3:latest", "qwen2.5-coder:7b"]
        );
    }

    #[test]
    fn parses_the_ollama_tags_response() {
        let body = r#"{"models":[{"name":"llama3:latest"},{"name":"qwen2.5-coder:7b"}]}"#;
        let tags: TagsResponse = serde_json::from_str(body).expect("tags");
        assert_eq!(
            normalize_models(tags.models.into_iter().map(|tag| tag.name).collect()),
            ["llama3:latest", "qwen2.5-coder:7b"]
        );
    }

    #[tokio::test]
    async fn installed_models_uses_the_local_http_api() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
        let address = listener.local_addr().expect("address");
        let server = tokio::task::spawn_blocking(move || {
            let (mut stream, _) = listener.accept().expect("connection");
            use std::io::{Read, Write};
            let mut bytes = [0u8; 1024];
            let read = stream.read(&mut bytes).expect("request");
            let request = String::from_utf8_lossy(&bytes[..read]);
            assert!(request.starts_with("GET /api/tags "), "{request}");
            let body = r#"{"models":[{"name":"llama3:latest"}]}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).expect("response");
        });
        let models = installed_models(&format!("http://{address}"))
            .await
            .expect("models");
        assert_eq!(models, ["llama3:latest"]);
        server.await.expect("server");
    }
}
