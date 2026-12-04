//! The repo the shell is looking at: name, root, remote, current branch and distance from the base.

use axum::{Json, extract::State};
use serde::Serialize;

use crate::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RepoView {
    name: Option<String>,
    root: Option<String>,
    remote_url: Option<String>,
    branch: Option<String>,
    ahead: Option<u32>,
    base: String,
}

/// Remote URLs may embed credentials. Drop the userinfo before exposing one to the web layer.
fn public_remote_url(remote: &str) -> String {
    let Some((scheme, rest)) = remote.split_once("://") else {
        // An scp-style `git@host:path` remote has no embedded secret.
        return remote.to_string();
    };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].find('@') {
        Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
        None => remote.to_string(),
    }
}

pub(crate) async fn get(State(state): State<AppState>) -> Json<RepoView> {
    let base = state.workspace().await.base.clone();
    let registry = state.inner.projects.read().await;
    if !registry.is_configured() {
        return Json(RepoView {
            name: None,
            root: None,
            remote_url: None,
            branch: None,
            ahead: None,
            base,
        });
    }
    let Some(project) = registry.active() else {
        return Json(RepoView {
            name: None,
            root: None,
            remote_url: None,
            branch: None,
            ahead: None,
            base,
        });
    };
    let repository = state.repository().await.ok();
    let mut warnings = Vec::new();
    let current = match &repository {
        Some(repository) => repository.current_branch(&project, &base, &mut warnings),
        None => {
            warnings.push("no Workspace plugin is bound".to_string());
            fluid_core::CurrentBranch {
                branch: None,
                ahead: None,
            }
        }
    };
    for warning in warnings {
        tracing::warn!(%warning, "repo: branch unavailable");
    }
    let root = project
        .repos
        .iter()
        .find(|repo| repo.key == project.active_repo)
        .map(|repo| {
            // `components()` drops the `.` of a single-repo project, so the root reads cleanly.
            std::path::Path::new(&project.workspace_root)
                .join(repo.local_path().unwrap_or("."))
                .components()
                .collect::<std::path::PathBuf>()
                .to_string_lossy()
                .into_owned()
        });
    let remote_url = repository
        .as_ref()
        .and_then(|repository| repository.origin_url(&project))
        .map(|url| public_remote_url(&url));
    Json(RepoView {
        name: Some(project.name.clone()),
        root,
        remote_url,
        branch: current.branch,
        ahead: current.ahead,
        base,
    })
}

#[cfg(test)]
mod tests {
    use crate::routes::test_support::get;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn reports_the_base_even_when_no_project_is_configured() {
        let (status, body) = get("/api/repo").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["base"], "main");
        assert!(body["branch"].is_null());
        assert!(body["remoteUrl"].is_null());
    }

    #[test]
    fn remote_urls_are_public_but_never_carry_credentials() {
        assert_eq!(
            super::public_remote_url("https://user:secret@github.com/badetitou/Model.git"),
            "https://github.com/badetitou/Model.git"
        );
        assert_eq!(
            super::public_remote_url("git@gitlab.example.com:group/project.git"),
            "git@gitlab.example.com:group/project.git"
        );
        assert_eq!(
            super::public_remote_url("https://gitlab.example.com/group/project"),
            "https://gitlab.example.com/group/project"
        );
    }
}
