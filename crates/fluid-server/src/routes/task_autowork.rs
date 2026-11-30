//! Autowork on forge issues (#125). Forge issues are read-only, but the autowork flag is queue state:
//! it only marks an open Todo issue for the global queue and never touches the forge. The flag lives
//! in the task store, is carried over each forge refresh (see `task_forge`) and resets on restart.

use fluid_core::{Task, TaskPatch, TaskStatus, TaskStore};

use crate::{error::ApiError, time::now_iso};

/// Applies a patch to a forge task. Only `autowork` may change, and only while the issue is an open
/// Todo: closed or in-flight issues cannot be queued.
pub(super) fn patch_forge_autowork(
    tasks: &mut TaskStore,
    key: &str,
    patch: &TaskPatch,
) -> Result<Task, ApiError> {
    let cached = tasks
        .get(key)
        .cloned()
        .ok_or_else(|| ApiError::not_found("task not found"))?;
    let only_autowork = patch.title.is_none()
        && patch.body.is_none()
        && patch.status.is_none()
        && patch.labels.is_none()
        && patch.milestone.is_none()
        && patch.branch.is_none();
    let Some(autowork) = patch.autowork.filter(|_| only_autowork) else {
        return Err(ApiError::bad_request(
            "connected forge issues are read-only",
        ));
    };
    if cached.status != TaskStatus::Todo {
        return Err(ApiError::bad_request(
            "only open Todo issues can be queued for autowork",
        ));
    }
    let mut task = cached;
    task.apply(
        &TaskPatch {
            autowork: Some(autowork),
            ..TaskPatch::default()
        },
        &now_iso(),
    );
    tasks.upsert(task.clone());
    Ok(task)
}
