use axum::{
    Json,
    extract::{Path, State},
};
use fluid_core::{PatchProposal, Project};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path as FsPath};

use crate::{
    AppState,
    projects::{
        ApplyRequest, EditError, active_project, parse_trust, prepare, repo_for, scope,
        write_atomic,
    },
    time::now_iso,
};

/// Rebase the active repo onto a task worktree. A worktree is a checkout of one member repo, so its
/// root is that repo's root, not the project workspace root; keeping the original `repo.path` would
/// resolve patches one directory too deep in multi-repo projects.
fn project_at(project: &Project, root: &FsPath) -> Project {
    let mut scoped = project.clone();
    scoped.workspace_root = root.to_string_lossy().to_string();
    let active = scoped.active_repo.clone();
    scoped.repos.retain(|repo| repo.key == active);
    for repo in &mut scoped.repos {
        repo.path = Some(".".into());
    }
    scoped
}

pub(crate) async fn propose_patch(
    State(state): State<AppState>,
    Json(mut proposal): Json<PatchProposal>,
) -> Result<Json<PatchProposal>, EditError> {
    let project = active_project(&state).await?;
    prepare(&project, &proposal.files)?;
    for file in &mut proposal.files {
        file.repo = Some(repo_for(&project, file)?);
    }
    let mut patches = state.inner.patches.write().await;
    if proposal.id.trim().is_empty() {
        let mut number = patches.len() + 1;
        while patches.contains_key(&format!("edit-{number}")) {
            number += 1;
        }
        proposal.id = format!("edit-{number}");
    }
    if patches.contains_key(&proposal.id) {
        return Err(EditError::bad(format!(
            "proposal `{}` already exists",
            proposal.id
        )));
    }
    patches.insert(proposal.id.clone(), proposal.clone());
    Ok(Json(proposal))
}

pub(crate) async fn list_patches(State(state): State<AppState>) -> Json<Vec<PatchProposal>> {
    let patches = state.inner.patches.read().await;
    Json(patches.values().cloned().collect())
}

pub(crate) async fn get_patch(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PatchProposal>, EditError> {
    state
        .inner
        .patches
        .read()
        .await
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or_else(|| EditError::not_found("proposal not found"))
}

pub(crate) async fn apply_patch(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ApplyRequest>,
) -> Result<Json<Value>, EditError> {
    parse_trust(&body)?;
    let proposal = state
        .inner
        .patches
        .read()
        .await
        .get(&id)
        .cloned()
        .ok_or_else(|| EditError::not_found("proposal not found"))?;
    let project = active_project(&state).await?;
    let worktree_root = state.inner.patch_roots.read().await.get(&id).cloned();
    let project = match &worktree_root {
        Some(root) => project_at(&project, root),
        None => project,
    };
    let prepared = prepare(&project, &proposal.files)?;
    let repos = proposal
        .files
        .iter()
        .map(|file| Ok((file.path.clone(), repo_for(&project, file)?)))
        .collect::<Result<BTreeMap<_, _>, EditError>>()?;
    let checkpoint = state.inner.checkpoints.write().await.create_scoped(
        format!("before {id}"),
        prepared.before,
        &now_iso(),
        prepared.shared_repo,
        prepared.repos,
    );
    if let Some(root) = worktree_root {
        state
            .inner
            .checkpoint_roots
            .write()
            .await
            .insert(checkpoint.id.clone(), root);
    }
    for (relative, path, contents) in &prepared.updates {
        write_atomic(relative, path, contents)?;
    }
    state.inner.applied_patches.write().await.insert(id.clone());
    Ok(Json(json!({
        "checkpointId": checkpoint.id,
        "files": proposal.files.iter().map(|file| &file.path).collect::<Vec<_>>(),
        "repo": checkpoint.repo,
        "repos": repos,
    })))
}

pub(crate) async fn list_checkpoints(State(state): State<AppState>) -> Json<Value> {
    let checkpoints = state.inner.checkpoints.read().await;
    Json(json!(
        checkpoints
            .list()
            .map(|checkpoint| json!({
                "id": checkpoint.id,
                "label": checkpoint.label,
                "createdAt": checkpoint.created_at,
                "files": checkpoint.files.keys().collect::<Vec<_>>(),
                "repo": checkpoint.repo,
                "fileRepos": checkpoint.file_repos,
            }))
            .collect::<Vec<_>>()
    ))
}

pub(crate) async fn restore_checkpoint(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, EditError> {
    let checkpoint = state
        .inner
        .checkpoints
        .read()
        .await
        .get(&id)
        .cloned()
        .ok_or_else(|| EditError::not_found("checkpoint not found"))?;
    let project = active_project(&state).await?;
    let worktree_root = state.inner.checkpoint_roots.read().await.get(&id).cloned();
    let project = match &worktree_root {
        Some(root) => project_at(&project, root),
        None => project,
    };
    let mut restored = Vec::new();
    let mut repos = BTreeMap::new();
    for (relative, contents) in &checkpoint.files {
        let key = checkpoint
            .file_repos
            .get(relative)
            .or(checkpoint.repo.as_ref())
            .cloned()
            .unwrap_or_else(|| project.active_repo.clone());
        let scoped = scope(&project, &key, relative)?;
        write_atomic(relative, &scoped.absolute_path, contents)?;
        restored.push(relative.clone());
        repos.insert(relative.clone(), key);
    }
    // Apply labels its checkpoint `before <patch id>`; restoring it makes that proposal pending again.
    if let Some(patch_id) = checkpoint.label.strip_prefix("before ") {
        state.inner.applied_patches.write().await.remove(patch_id);
    }
    Ok(Json(json!({ "restored": restored, "repos": repos })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn worktree_project_rebases_the_active_repo_to_the_worktree_root() {
        let project: Project = serde_json::from_value(json!({
            "id": "p",
            "name": "p",
            "workspaceRoot": "/workspace",
            "repos": [
                { "key": "app", "path": "apps/app" },
                { "key": "lib", "path": "libs/lib" }
            ],
            "activeRepo": "app",
        }))
        .expect("project");
        let root = FsPath::new("/workspace/apps/app/.fluid-coding/worktrees/local-12");
        let scoped = project_at(&project, root);
        assert_eq!(scoped.workspace_root, root.to_string_lossy());
        assert_eq!(scoped.repos.len(), 1);
        assert_eq!(scoped.repos[0].key, "app");
        assert_eq!(scoped.repos[0].path.as_deref(), Some("."));
    }
}
