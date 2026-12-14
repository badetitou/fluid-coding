//! Parent-task orchestration (ADR-0083). A stacked parent that is started does not run an agent
//! itself: the pure `fluid_core::next_child` picks the child to start and the branch it builds on,
//! and the child starts through the ordinary start flow, so there is still one agent slot and one
//! worktree per child. This module only performs the decision.

use fluid_core::{
    ChainIdle, NextChild, Orchestration, Task, TaskContext, TaskPatch, TaskSource, TaskStatus,
    TaskStore, chain_idle, handoff_prompt_for, next_child,
};
use serde::Serialize;

use super::task_start::{StartTaskResponse, start_run, start_run_with};
use crate::{AppState, error::ApiError};

/// What starting a task did.
pub(crate) enum StartOutcome {
    /// An agent started on the task itself (today's behaviour).
    Started(StartTaskResponse),
    /// A stacked parent started its next child.
    Child {
        parent: String,
        child: String,
        started: StartTaskResponse,
    },
    /// A stacked parent had nothing to start; the reason is for the user.
    Idle { parent: String, reason: ChainIdle },
}

/// The orchestration part of a drop response, so nothing is silent.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OrchestrationReport {
    pub(crate) parent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) child: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) idle: Option<ChainIdle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) message: Option<&'static str>,
}

impl StartOutcome {
    pub(crate) fn report(&self) -> Option<OrchestrationReport> {
        match self {
            Self::Started(_) => None,
            Self::Child { parent, child, .. } => Some(OrchestrationReport {
                parent: parent.clone(),
                child: Some(child.clone()),
                idle: None,
                message: None,
            }),
            Self::Idle { parent, reason } => Some(OrchestrationReport {
                parent: parent.clone(),
                child: None,
                idle: Some(*reason),
                message: Some(reason.message()),
            }),
        }
    }

    pub(crate) fn started(&self) -> Option<&StartTaskResponse> {
        match self {
            Self::Started(started) | Self::Child { started, .. } => Some(started),
            Self::Idle { .. } => None,
        }
    }
}

/// The live children of `parent`, read from the `parent` links so it never depends on a stale list.
pub(crate) fn children_of(tasks: &TaskStore, parent: &str) -> Vec<Task> {
    tasks
        .values()
        .filter(|task| task.parent.as_deref() == Some(parent))
        .cloned()
        .collect()
}

fn is_stacked(task: &Task, children: &[Task]) -> bool {
    task.orchestration == Orchestration::Stacked && !children.is_empty()
}

/// Starts `key`: a stacked parent with children starts its next child, any other task starts itself.
pub(crate) async fn start_or_orchestrate(
    state: &AppState,
    key: &str,
    context: &TaskContext,
) -> Result<StartOutcome, ApiError> {
    let (task, children) = {
        let workspace = state.workspace().await;
        let tasks = workspace.tasks.read().await;
        let task = tasks
            .get(key)
            .cloned()
            .ok_or_else(|| ApiError::not_found("task not found"))?;
        let children = children_of(&tasks, key);
        (task, children)
    };
    if !is_stacked(&task, &children) {
        return Ok(StartOutcome::Started(start_run(state, key, context).await?));
    }
    let Some(next) = next_child(&children, &[]) else {
        let reason = chain_idle(&children, &[]);
        tracing::info!(parent = %key, ?reason, "stacked parent has no child to start");
        return Ok(StartOutcome::Idle {
            parent: key.to_string(),
            reason,
        });
    };
    let started = start_child(state, &next, context).await?;
    mark_parent_in_progress(state, &task).await;
    Ok(StartOutcome::Child {
        parent: key.to_string(),
        child: next.key,
        started,
    })
}

/// Starts one chain child on its predecessor's branch, through the ordinary start flow.
pub(crate) async fn start_child(
    state: &AppState,
    next: &NextChild,
    context: &TaskContext,
) -> Result<StartTaskResponse, ApiError> {
    tracing::info!(child = %next.key, base = ?next.base_branch, "stacked chain starting child");
    let context = TaskContext {
        base_branch: next.base_branch.clone(),
        ..context.clone()
    };
    start_run_with(state, &next.key, &context, handoff_prompt_for).await
}

/// The parent sits In Progress while its chain runs, which is what the autowork tick looks for.
async fn mark_parent_in_progress(state: &AppState, parent: &Task) {
    if parent.source != TaskSource::Local || parent.status == TaskStatus::InProgress {
        return;
    }
    let patch = TaskPatch {
        status: Some(TaskStatus::InProgress),
        ..Default::default()
    };
    let workspace = state.workspace().await;
    let mut tasks = workspace.tasks.write().await;
    if let Err(error) = super::task_local::patch_local(state, &mut tasks, &parent.key, &patch).await
    {
        tracing::warn!(parent = %parent.key, ?error, "could not move the stacked parent to In Progress");
    }
}

#[cfg(test)]
#[path = "task_orchestrate_tests.rs"]
mod tests;
