//! Pure, lexical parsing of untrusted setup chat. No I/O, no network and no LLM inference.

use crate::{ProjectKind, validate_remote_repo_url};

use super::ChatHints;

/// Extract only a local-looking path, a validated remote repo URL and an explicit project name.
/// A remote URL is data for `kind: pharo`; it is never treated as a local path.
pub fn parse_chat(text: &str) -> ChatHints {
    let tokens = text.split_whitespace().collect::<Vec<_>>();
    let root = tokens
        .iter()
        .find_map(|token| {
            let trimmed = trim_token(token);
            (trimmed.starts_with("~/") || trimmed.starts_with('/')).then(|| trimmed.to_string())
        })
        .unwrap_or_default();
    let remote_url = tokens
        .iter()
        .find_map(|token| {
            let trimmed = trim_token(token);
            validate_remote_repo_url(trimmed)
                .ok()
                .map(|()| trimmed.to_string())
        })
        .unwrap_or_default();
    let invalid_remote_url = if remote_url.is_empty() {
        tokens
            .iter()
            .map(|token| trim_token(token))
            .find(|token| looks_like_remote_url(token) && validate_remote_repo_url(token).is_err())
            .unwrap_or_default()
            .to_string()
    } else {
        String::new()
    };
    let explicit_name = tokens
        .iter()
        .position(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "project" | "called" | "named"
            )
        })
        .and_then(|index| tokens.get(index + 1))
        .map(|token| trim_token(token))
        .filter(|token| {
            !token.is_empty()
                && !token.starts_with('~')
                && !token.starts_with('/')
                && validate_remote_repo_url(token).is_err()
        })
        .unwrap_or_default();
    let name = if explicit_name.is_empty() {
        remote_repo_name(&remote_url).unwrap_or_default()
    } else {
        explicit_name.to_string()
    };
    let kind = if remote_url.is_empty() {
        ProjectKind::Local
    } else {
        ProjectKind::Pharo
    };
    ChatHints {
        name,
        root,
        remote_url,
        kind,
        invalid_remote_url,
    }
}

/// Repository part of a validated remote URL, without the `.git` suffix. Never invents a value.
pub fn remote_repo_name(url: &str) -> Option<String> {
    validate_remote_repo_url(url).ok()?;
    let remote = url.trim();
    let path = if let Some(rest) = remote.strip_prefix("git@") {
        rest.split_once(':').map(|(_, path)| path)?
    } else {
        remote
            .split_once("://")?
            .1
            .split_once('/')
            .map(|(_, path)| path)?
    };
    let name = path
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    (!name.is_empty()).then_some(name)
}

/// Metadata-only root data for a remote project. Upper layers expand and create it at Apply.
pub fn pharo_metadata_root(repo_key: &str) -> String {
    format!("~/.fluid-coding/projects/{repo_key}")
}

fn looks_like_remote_url(token: &str) -> bool {
    token.starts_with("git@")
        || ["http://", "https://", "ssh://", "git://"]
            .iter()
            .any(|scheme| token.to_ascii_lowercase().starts_with(scheme))
}

fn trim_token(token: &str) -> &str {
    token.trim_matches(|c: char| matches!(c, ',' | ';' | '.' | ':' | ')' | '(' | '"' | '\''))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_url_is_never_a_local_path() {
        let hints = parse_chat("Set up https://github.com/badetitou/Model.git for me");
        assert_eq!(hints.root, "");
        assert_eq!(hints.remote_url, "https://github.com/badetitou/Model.git");
        assert_eq!(hints.kind, ProjectKind::Pharo);
        assert_eq!(hints.name, "Model");
    }

    #[test]
    fn local_paths_and_explicit_names_still_work() {
        let hints = parse_chat("I want to work on project Atlas at ~/dev/atlas.");
        assert_eq!(hints.root, "~/dev/atlas");
        assert_eq!(hints.remote_url, "");
        assert_eq!(hints.kind, ProjectKind::Local);
        assert_eq!(hints.name, "Atlas");
    }

    #[test]
    fn scp_urls_are_recognised_and_invalid_urls_are_ignored() {
        assert_eq!(
            remote_repo_name("git@github.com:badetitou/Model.git"),
            Some("Model".to_string())
        );
        assert_eq!(remote_repo_name("http://127.0.0.1:4000"), None);
        let invalid = parse_chat("use https://github.com/only-owner");
        assert_eq!(invalid.invalid_remote_url, "https://github.com/only-owner");
        assert_eq!(invalid.kind, ProjectKind::Local);
        assert_eq!(parse_chat("try /not/a/repo.git").kind, ProjectKind::Local);
    }

    #[test]
    fn metadata_root_is_pure_data() {
        assert_eq!(
            pharo_metadata_root("model"),
            "~/.fluid-coding/projects/model"
        );
    }
}
