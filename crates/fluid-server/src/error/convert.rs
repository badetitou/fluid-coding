//! Conversions into and out of `ApiError` that read its private fields.

use fluid_core::{AnalysisError, MarketplaceError, MarketplaceErrorCode};

use super::ApiError;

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

impl From<ApiError> for AnalysisError {
    /// A refusal of the app (no configured project, no Workspace plugin) as "not ready", with its message.
    fn from(error: ApiError) -> Self {
        Self::NotReady {
            message: error.message,
        }
    }
}
