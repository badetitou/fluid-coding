//! Resolves `?parent=<task key>` for the session analysis: the sessions of the parent's child
//! tasks, so a run that spans several tickets can be read as one graph.

use crate::{AppState, error::ApiError};

/// The most sessions one analysis takes, as for the `ids` query.
const MAX_SESSIONS: usize = 20;

pub(super) struct ParentSessions {
    pub(super) key: String,
    pub(super) title: String,
    pub(super) session_ids: Vec<String>,
}

pub(super) async fn resolve_parent(
    state: &AppState,
    key: &str,
) -> Result<ParentSessions, ApiError> {
    let workspace = state.workspace().await;
    let (title, children) = {
        let tasks = workspace.tasks.read().await;
        let parent = tasks
            .get_nested(key)
            .ok_or_else(|| ApiError::not_found(format!("parent task `{key}` not found")))?;
        (parent.title, parent.children)
    };
    let chat_store = state.inner.chat_sessions.lock().await;
    let mut summaries: Vec<_> = chat_store
        .list()?
        .into_iter()
        .filter(|summary| children.contains(&summary.task_key))
        .collect();
    // The oldest conversation first, so the chain reads in the order it ran.
    summaries.sort_by(|a, b| a.updated_at.cmp(&b.updated_at).then(a.id.cmp(&b.id)));
    let session_ids = summaries
        .into_iter()
        .map(|summary| summary.id)
        .take(MAX_SESSIONS)
        .collect();
    Ok(ParentSessions {
        key: key.to_string(),
        title,
        session_ids,
    })
}
