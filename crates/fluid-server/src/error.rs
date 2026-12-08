use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fluid_core::{MarketplaceError, MarketplaceErrorCode, PluginError, SetupError};

use crate::RegistryError;
use crate::chat_sessions::ChatSessionError;
use crate::session_traces::SessionTraceError;
use fluid_core::{BranchDeleteError, MergeError, WorktreeStartError};
use fluid_index::TaskWriteError;
use serde_json::json;

#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    message: String,
    /// Machine-readable cause and the paths involved, for refusals the UI explains in detail.
    code: Option<&'static str>,
    files: Vec<String>,
}

impl ApiError {
    pub(crate) fn bad_request(error: impl std::fmt::Display) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: error.to_string(),
            code: None,
            files: Vec::new(),
        }
    }

    pub(crate) fn unprocessable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    pub(crate) fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    /// The upstream forge refused or failed a request the user asked for.
    pub(crate) fn bad_gateway(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    /// The feature cannot run in this environment (for example no local network address).
    pub(crate) fn unavailable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    /// The caller is known but may not do this (for example a network caller on a loopback-only setting).
    pub(crate) fn forbidden(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    pub(crate) fn unauthorized(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    pub(crate) fn gone(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::GONE,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    pub(crate) fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    /// The request is valid but the current state of the repo forbids it.
    pub(crate) fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }

    /// The main checkout has uncommitted changes, so a merge into it was refused.
    pub(crate) fn main_dirty(files: Vec<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: format!(
                "the main checkout has uncommitted changes: {}",
                files.join(", ")
            ),
            code: Some("main_dirty"),
            files,
        }
    }

    /// The message the response carries.
    pub(crate) fn message(&self) -> &str {
        &self.message
    }

    /// Attaches the machine-readable `code` the client matches on.
    pub(crate) fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }

    pub(crate) fn payload_too_large(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::PAYLOAD_TOO_LARGE,
            message: message.into(),
            code: None,
            files: Vec::new(),
        }
    }
}

impl From<MarketplaceError> for ApiError {
    /// Each marketplace refusal keeps its wire `code`, so the page can explain it. The status says who
    /// is at fault: a missing catalog is a conflict, an unreachable one is a bad gateway, a file that
    /// fails its checks is unprocessable, and a local write failure is ours.
    fn from(error: MarketplaceError) -> Self {
        use MarketplaceErrorCode as Code;
        let code = error.code.as_str();
        let message = error.message;
        let api = match error.code {
            Code::NotConfigured | Code::Required => Self::conflict(message),
            Code::CatalogUnavailable | Code::DownloadFailed => Self::bad_gateway(message),
            Code::NotInCatalog | Code::NotInstalled => Self::not_found(message),
            Code::InvalidCatalog
            | Code::InvalidManifest
            | Code::ChecksumMismatch
            | Code::ManifestMismatch
            | Code::InvalidSettings => Self::unprocessable(message),
            Code::Io => Self::internal(message),
        };
        api.with_code(code)
    }
}

impl From<PluginError> for ApiError {
    fn from(error: PluginError) -> Self {
        Self::bad_request(error)
    }
}

impl ApiError {
    /// A failed forge call, in the status the route chose for forge failures (`otherwise`). An
    /// operation the plugin does not offer is the caller's request that cannot be served: 422.
    pub(crate) fn forge(
        error: fluid_core::ForgeError,
        otherwise: impl FnOnce(String) -> Self,
    ) -> Self {
        if error.is_unsupported() {
            Self::unprocessable(error.message())
        } else {
            otherwise(error.to_string())
        }
    }
}

impl From<SetupError> for ApiError {
    fn from(error: SetupError) -> Self {
        match error {
            SetupError::Io(message) => Self {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                message,
                code: None,
                files: Vec::new(),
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
            BranchDeleteError::Git(_) | BranchDeleteError::BranchKept(_) => {
                Self::internal(error.to_string())
            }
        }
    }
}

impl From<MergeError> for ApiError {
    fn from(error: MergeError) -> Self {
        match error {
            MergeError::NoActiveRepo => Self::bad_request(error),
            MergeError::UnknownBranch(_) => Self::not_found(error.to_string()),
            MergeError::MergeInProgress => Self::conflict(error.to_string()),
            MergeError::DirtyMain(files) => Self::main_dirty(files),
            MergeError::Git(_) => Self::unprocessable(error.to_string()),
        }
    }
}

impl From<WorktreeStartError> for ApiError {
    fn from(error: WorktreeStartError) -> Self {
        match error {
            WorktreeStartError::InvalidName(_) | WorktreeStartError::NoActiveRepo => {
                Self::bad_request(error)
            }
            WorktreeStartError::Io(_)
            | WorktreeStartError::NotAWorktree(_)
            | WorktreeStartError::Git(_) => Self::internal(error.to_string()),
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
        let mut body = json!({ "error": self.message });
        if let (Some(code), Some(object)) = (self.code, body.as_object_mut()) {
            object.insert("code".into(), json!(code));
            object.insert("files".into(), json!(self.files));
        }
        (self.status, Json(body)).into_response()
    }
}
