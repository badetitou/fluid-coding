//! Deterministic proposal for a remote-only Pharo project. No filesystem scans and no source
//! writes: everything here is derived from the validated URL and the declared plugin manifest.

use fluid_core::{
    ProjectError, ProjectKind, SetupError, SetupFacts, SetupPluginChoice, SetupProject,
    SetupProposal, SetupRepoProposal, SetupRequest, SetupSource, SetupTaskProvider,
    permissions_from_plugins, pharo_metadata_root, remote_repo_name, repo_key_from_path,
    validate_declared_permissions, validate_proposal, validate_remote_repo_url, validate_root_text,
};

use super::SetupContext;

const PHARO_LIVE_ID: &str = "pharo-live";
const PHARO_REASON: &str = "Remote Pharo project uses the declared PLexus provider";

pub(crate) fn propose(
    request: &SetupRequest,
    facts: &SetupFacts,
    context: Option<&SetupContext>,
) -> Result<SetupProposal, SetupError> {
    let guided = request.guided();
    let hints = request
        .chat_text()
        .map(fluid_core::parse_chat)
        .unwrap_or_default();
    if !hints.invalid_remote_url.is_empty() {
        return Err(invalid_url(&hints.invalid_remote_url));
    }
    let remote = guided
        .repos
        .iter()
        .find_map(|repo| repo.remote_url.as_deref())
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .unwrap_or(hints.remote_url.as_str());
    if remote.is_empty() {
        return Err(SetupError::Project(ProjectError::MissingRemoteUrl(
            "pharo".to_string(),
        )));
    }
    validate_remote_repo_url(remote).map_err(|_| invalid_url(remote))?;
    let repo_name = remote_repo_name(remote).ok_or_else(|| invalid_url(remote))?;
    let derived_key = repo_key_from_path(&repo_name);
    let repo_key = guided
        .repos
        .first()
        .map(|repo| repo.repo_key.as_str())
        .filter(|key| !key.trim().is_empty())
        .unwrap_or(derived_key.as_str())
        .to_string();
    let name = first_nonblank(&[guided.name.trim(), hints.name.as_str(), repo_name.as_str()])
        .unwrap_or("project")
        .to_string();
    let root = if guided.kind.is_pharo() && !guided.root.trim().is_empty() {
        validate_root_text(&guided.root)?;
        guided.root.trim().to_string()
    } else {
        pharo_metadata_root(&repo_key)
    };
    let languages = if guided.languages.is_empty() {
        vec!["pharo".to_string()]
    } else {
        guided.languages.clone()
    };
    let repos = if guided.kind.is_pharo() && !guided.repos.is_empty() {
        guided
            .repos
            .iter()
            .map(|repo| SetupRepoProposal {
                repo_key: repo.repo_key.clone(),
                path: None,
                remote_url: Some(remote.to_string()),
                languages: languages.clone(),
            })
            .collect()
    } else {
        vec![SetupRepoProposal {
            repo_key,
            path: None,
            remote_url: Some(remote.to_string()),
            languages,
        }]
    };
    let known_ids = facts
        .known_plugins
        .iter()
        .map(|manifest| manifest.id.clone())
        .collect::<Vec<_>>();
    if !known_ids.iter().any(|id| id == PHARO_LIVE_ID) {
        return Err(SetupError::UnknownPlugin(PHARO_LIVE_ID.to_string()));
    }
    let mut plugins = vec![SetupPluginChoice {
        id: PHARO_LIVE_ID.to_string(),
        enabled: true,
        reason: PHARO_REASON.to_string(),
    }];
    for id in &guided.plugins {
        if id != PHARO_LIVE_ID
            && known_ids.contains(id)
            && !plugins.iter().any(|choice| choice.id == *id)
        {
            plugins.push(SetupPluginChoice {
                id: id.clone(),
                enabled: true,
                reason: "Selected in setup".to_string(),
            });
        }
    }
    let permissions = permissions_from_plugins(&plugins, &facts.known_plugins);
    let mut warnings = vec![
        "Remote Pharo project: no checkout or Tonel files are read or written.".to_string(),
        "The metadata root is created only when Create project is applied.".to_string(),
    ];
    if let Some(context) = context {
        if !context.has_pharo_tools() {
            warnings.push(
                "Node and PLexus (npx) are required before Create project can apply.".to_string(),
            );
        }
    }
    let mut proposal = SetupProposal {
        source: SetupSource::Deterministic,
        project: SetupProject { name, root },
        kind: ProjectKind::Pharo,
        pharo_config: Some(guided.pharo_config.clone().unwrap_or_default()),
        repos,
        plugins,
        permissions,
        trust: guided.trust,
        task_provider: SetupTaskProvider::Github,
        questions: Vec::new(),
        warnings,
    };
    validate_proposal(&proposal, &known_ids)?;
    validate_declared_permissions(&proposal, &facts.known_plugins)?;
    proposal = fluid_core::merge_enrichment(proposal, facts.enrichment.clone());
    Ok(proposal)
}

fn invalid_url(url: &str) -> SetupError {
    SetupError::Project(ProjectError::InvalidRemoteUrl(url.to_string()))
}

fn first_nonblank<'a>(values: &[&'a str]) -> Option<&'a str> {
    values
        .iter()
        .copied()
        .find(|value| !value.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::pharo_live_plugin_manifest;
    use fluid_core::ProjectPharoConfig;

    fn request(text: &str) -> SetupRequest {
        SetupRequest::Chat {
            text: text.to_string(),
            guided: None,
        }
    }

    #[test]
    fn a_chat_url_produces_a_remote_only_proposal() {
        let facts = SetupFacts {
            known_plugins: vec![pharo_live_plugin_manifest()],
            ..SetupFacts::default()
        };
        let proposal = propose(
            &request("Set up https://github.com/badetitou/Model.git"),
            &facts,
            None,
        )
        .expect("proposal");
        assert_eq!(proposal.kind, ProjectKind::Pharo);
        assert_eq!(proposal.task_provider, SetupTaskProvider::Github);
        assert_eq!(proposal.pharo_config, Some(ProjectPharoConfig::default()));
        assert_eq!(proposal.repos[0].path, None);
        assert_eq!(
            proposal.repos[0].remote_url.as_deref(),
            Some("https://github.com/badetitou/Model.git")
        );
        assert_eq!(proposal.plugins[0].id, PHARO_LIVE_ID);
        assert_eq!(proposal.permissions.len(), 2);
        assert_eq!(proposal.project.root, "~/.fluid-coding/projects/model");
    }

    #[test]
    fn an_invalid_chat_url_is_a_typed_error() {
        let facts = SetupFacts {
            known_plugins: vec![pharo_live_plugin_manifest()],
            ..SetupFacts::default()
        };
        assert!(matches!(
            propose(&request("use https://github.com/only-owner"), &facts, None),
            Err(SetupError::Project(ProjectError::InvalidRemoteUrl(_)))
        ));
    }

    #[test]
    fn a_missing_live_manifest_is_not_silently_dropped() {
        assert!(matches!(
            propose(
                &request("Set up https://github.com/badetitou/Model.git"),
                &SetupFacts::default(),
                None
            ),
            Err(SetupError::UnknownPlugin(id)) if id == PHARO_LIVE_ID
        ));
    }
}
