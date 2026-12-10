//! `.fluid/tags.json` for the routes: one lock per project file, validation before every write.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use fluid_core::{TagDefinitions, TagError, validate_definitions};
use fluid_index::TagStoreError;

use crate::{AppState, error::ApiError, projects::configured_project};

/// The project root the `.fluid/` files live in.
pub(crate) async fn project_root(state: &AppState) -> Result<PathBuf, ApiError> {
    Ok(PathBuf::from(
        configured_project(state).await?.workspace_root,
    ))
}

impl From<TagStoreError> for ApiError {
    fn from(error: TagStoreError) -> Self {
        tracing::warn!(%error, "tag file failed");
        match error {
            TagStoreError::Read { .. } | TagStoreError::Write { .. } => {
                Self::internal(error.to_string()).with_code(error.code())
            }
            _ => Self::conflict(error.to_string()).with_code(error.code()),
        }
    }
}

/// A refused edit: the definitions would be invalid, or the request names something that is not there.
pub(crate) enum Refusal {
    Invalid(Vec<TagError>),
    Api(ApiError),
}

impl From<ApiError> for Refusal {
    fn from(error: ApiError) -> Self {
        Self::Api(error)
    }
}

fn lock_for(root: &Path) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    locks.entry(root.to_path_buf()).or_default().clone()
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, TagStoreError> + Send + 'static,
) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ApiError::internal(format!("tag task stopped: {error}")))?
        .map_err(ApiError::from)
}

pub(crate) async fn read_defs(root: &Path) -> Result<TagDefinitions, ApiError> {
    let root = root.to_path_buf();
    blocking(move || fluid_index::read_tag_definitions(&root)).await
}

/// Reads, edits, validates and writes the definitions under the project's lock, then drops the cached
/// resolution. Nothing is written when `edit` or the validation refuses.
pub(crate) async fn mutate_defs(
    root: &Path,
    edit: impl FnOnce(&mut TagDefinitions) -> Result<(), Refusal> + Send,
) -> Result<TagDefinitions, Refusal> {
    let lock = lock_for(root);
    let _guard = lock.lock().await;
    let mut defs = read_defs(root).await?;
    edit(&mut defs)?;
    save(root, defs).await
}

/// Validates and writes whole definitions (the page's Save), under the same lock.
pub(crate) async fn replace_defs(
    root: &Path,
    defs: TagDefinitions,
) -> Result<TagDefinitions, Refusal> {
    let lock = lock_for(root);
    let _guard = lock.lock().await;
    save(root, defs).await
}

async fn save(root: &Path, defs: TagDefinitions) -> Result<TagDefinitions, Refusal> {
    let errors = validate_definitions(&defs);
    if !errors.is_empty() {
        return Err(Refusal::Invalid(errors));
    }
    let (path, to_write) = (root.to_path_buf(), defs.clone());
    blocking(move || fluid_index::write_tag_definitions(&path, &to_write)).await?;
    super::invalidate(root);
    Ok(defs)
}
