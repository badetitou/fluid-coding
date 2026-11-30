use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::{PluginError, SetupError, TagError};

use crate::RegistryError;
use crate::chat_sessions::ChatSessionError;
use crate::session_traces::SessionTraceError;
use fluid_index::{BranchDeleteError, TaskWriteError, TeamsFileError, WorktreeStartError};
use serde_json::json;

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub(crate) fn bad_request(error: impl std::fmt::Display) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: error.to_string(),
        }
    }

    pub(crate) fn unprocessable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            message: message.into(),
        }
    }

    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }

    /// The upstream forge refused or failed a request the user asked for.
    pub(crate) fn bad_gateway(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: message.into(),
        }
    }

    /// The feature cannot run in this environment (for example no local network address).
    pub(crate) fn unavailable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: message.into(),
        }
    }

    pub(crate) fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: message.into(),
        }
    }

    pub(crate) fn gone(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::GONE,
            message: message.into(),
        }
    }

    pub(crate) fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    /// The request is valid but the current state of the repo forbids it.
    pub(crate) fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: message.into(),
        }
    }

    pub(crate) fn payload_too_large(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::PAYLOAD_TOO_LARGE,
            message: message.into(),
        }
    }
}

impl From<TagError> for ApiError {
    fn from(error: TagError) -> Self {
        Self::bad_request(error)
    }
}

impl From<PluginError> for ApiError {
    fn from(error: PluginError) -> Self {
        Self::bad_request(error)
    }
}

impl From<SetupError> for ApiError {
    fn from(error: SetupError) -> Self {
        match error {
            SetupError::Io(message) => Self {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                message,
            },
            SetupError::MissingTool(tool) => {
                Self::unavailable(format!("required tool `{tool}` is not installed"))
            }
            other => Self::bad_request(other),
        }
    }
}

impl From<RegistryError> for ApiError {
    fn from(error: RegistryError) -> Self {
        match error {
            RegistryError::NotFound(message) => Self::not_found(message),
            other => Self::bad_request(other),
        }
    }
}

impl From<ChatSessionError> for ApiError {
    fn from(error: ChatSessionError) -> Self {
        let message = error.to_string();
        match &error {
            ChatSessionError::InvalidId => Self::bad_request(message),
            ChatSessionError::NotFound(_) => Self::not_found(message),
            ChatSessionError::NotOnNow(_) => Self::conflict(message),
            ChatSessionError::Io(_) | ChatSessionError::Json(_) => Self::internal(message),
        }
    }
}

impl From<BranchDeleteError> for ApiError {
    fn from(error: BranchDeleteError) -> Self {
        match error {
            BranchDeleteError::NoActiveRepo => Self::bad_request(error),
            BranchDeleteError::UnknownBranch(_) => Self::not_found(error.to_string()),
            BranchDeleteError::Refused { .. } => Self::conflict(error.to_string()),
            BranchDeleteError::Git(_) => Self::internal(error.to_string()),
        }
    }
}

impl From<WorktreeStartError> for ApiError {
    fn from(error: WorktreeStartError) -> Self {
        match error {
            WorktreeStartError::InvalidName(_) | WorktreeStartError::NoActiveRepo => {
                Self::bad_request(error)
            }
            WorktreeStartError::Io(_) | WorktreeStartError::Git(_) => {
                Self::internal(error.to_string())
            }
        }
    }
}

impl From<TaskWriteError> for ApiError {
    fn from(error: TaskWriteError) -> Self {
        match error {
            TaskWriteError::Disabled | TaskWriteError::NoRepo | TaskWriteError::NotLocal => {
                Self::bad_request(error)
            }
            TaskWriteError::NotFound(_) => Self::not_found(error.to_string()),
            TaskWriteError::NumberOverflow
            | TaskWriteError::InvalidPath(_)
            | TaskWriteError::Read { .. }
            | TaskWriteError::Write { .. } => Self::internal(error.to_string()),
        }
    }
}

impl From<TeamsFileError> for ApiError {
    fn from(error: TeamsFileError) -> Self {
        Self::internal(error.to_string())
    }
}

impl From<SessionTraceError> for ApiError {
    fn from(error: SessionTraceError) -> Self {
        let message = error.to_string();
        match &error {
            SessionTraceError::InvalidId => Self::bad_request(message),
            SessionTraceError::TooLarge(_) => Self::payload_too_large(message),
            SessionTraceError::Io(_) | SessionTraceError::Json(_) => Self::internal(message),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}
