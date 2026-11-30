//! Native file picker for chat attachments (ADR-0052). The server runs on the user's machine, so it
//! asks the operating system's own chooser for a file and returns that file's absolute path. A
//! browser cannot provide the path itself (ADR-0049).

use axum::Json;
use serde::Serialize;

use crate::error::ApiError;

/// `path` is null when the user cancelled the picker: a cancel is not an error.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PickAttachmentResponse {
    pub(crate) path: Option<String>,
}

/// AppleScript error number for "User canceled" (`osascript` exits 1 and prints it on stderr).
const USER_CANCELED: &str = "-128";

/// Reads the outcome of the picker process: a chosen path, a cancel, or a failure.
pub(crate) fn interpret_picker_output(
    success: bool,
    stdout: &str,
    stderr: &str,
) -> Result<Option<String>, ApiError> {
    if success {
        let path = stdout.trim_end_matches(['\n', '\r']);
        if path.is_empty() {
            return Err(ApiError::internal("the file picker returned no path"));
        }
        return Ok(Some(path.to_string()));
    }
    if stderr.contains(USER_CANCELED) {
        return Ok(None);
    }
    Err(ApiError::internal(format!(
        "the file picker failed: {}",
        stderr.trim()
    )))
}

#[cfg(target_os = "macos")]
async fn run_picker() -> Result<Option<String>, ApiError> {
    let script = r#"POSIX path of (choose file with prompt "Attach a file to the agent")"#;
    let output = tokio::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .output()
        .await
        .map_err(|error| ApiError::internal(format!("could not open the file picker: {error}")))?;
    interpret_picker_output(
        output.status.success(),
        &String::from_utf8_lossy(&output.stdout),
        &String::from_utf8_lossy(&output.stderr),
    )
}

#[cfg(not(target_os = "macos"))]
async fn run_picker() -> Result<Option<String>, ApiError> {
    Err(ApiError::unavailable(
        "the native file picker is only available on macOS",
    ))
}

/// Opens the system file chooser and answers with the chosen path, or null when cancelled.
pub(crate) async fn pick() -> Result<Json<PickAttachmentResponse>, ApiError> {
    let path = run_picker().await?;
    tracing::info!(picked = path.is_some(), "attachment picker closed");
    Ok(Json(PickAttachmentResponse { path }))
}

#[cfg(test)]
mod tests {
    use super::interpret_picker_output;

    #[test]
    fn returns_the_chosen_path_without_its_line_break() {
        let path = interpret_picker_output(true, "/Users/me/spec.pdf\n", "").unwrap();
        assert_eq!(path.as_deref(), Some("/Users/me/spec.pdf"));
    }

    #[test]
    fn keeps_spaces_inside_the_path() {
        let path = interpret_picker_output(true, "/Users/me/my spec.pdf\n", "").unwrap();
        assert_eq!(path.as_deref(), Some("/Users/me/my spec.pdf"));
    }

    #[test]
    fn a_cancel_is_not_an_error() {
        let stderr = "execution error: User canceled. (-128)\n";
        assert_eq!(interpret_picker_output(false, "", stderr).unwrap(), None);
    }

    #[test]
    fn a_failed_picker_is_an_error() {
        assert!(interpret_picker_output(false, "", "execution error: boom (-1708)").is_err());
    }

    #[test]
    fn an_empty_success_is_an_error() {
        assert!(interpret_picker_output(true, "\n", "").is_err());
    }
}
