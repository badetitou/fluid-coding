//! `POST /api/runs/{run}/delegate`: the route the MCP bridge calls for each `delegate` tool call of a
//! team lead (ADR-0055). It stays open until the member finishes, which can take many minutes.
//!
//! Auth is the run's bearer token, compared in constant time. The bridge sends no `Origin`, so the
//! ADR-0030 policy lets it through. Errors use `{ "error": { "code", "message" } }`, which the bridge
//! forwards to the lead as a typed tool error; none of them ends the lead's run.

use axum::{
    Json,
    body::Bytes,
    extract::Path,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::json;

use crate::{
    AppState,
    agents::team::{self, DelegateError},
};

#[derive(Debug, Deserialize)]
struct DelegateBody {
    member: String,
    task: String,
}

pub(super) struct DelegateFailure {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl DelegateFailure {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }
}

impl IntoResponse for DelegateFailure {
    fn into_response(self) -> Response {
        let body = json!({ "error": { "code": self.code, "message": self.message } });
        (self.status, Json(body)).into_response()
    }
}

impl From<DelegateError> for DelegateFailure {
    fn from(error: DelegateError) -> Self {
        let status = match &error {
            DelegateError::Invalid(_) | DelegateError::Provider(_) => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            DelegateError::Stopped => StatusCode::CONFLICT,
            DelegateError::Failed(_) => StatusCode::BAD_GATEWAY,
        };
        tracing::warn!(code = error.code(), message = %error.message(), "delegation refused or failed");
        Self::new(status, error.code(), error.message())
    }
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
}

pub(super) async fn delegate(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, DelegateFailure> {
    let run = team::lookup(&run_id).ok_or_else(|| {
        DelegateFailure::new(
            StatusCode::NOT_FOUND,
            "unknown_run",
            "no team run with this id",
        )
    })?;
    if !bearer(&headers).is_some_and(|token| run.token_matches(token)) {
        return Err(DelegateFailure::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing or wrong run token",
        ));
    }
    let body: DelegateBody = serde_json::from_slice(&body).map_err(|error| {
        DelegateFailure::new(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            format!("expected {{ member, task }}: {error}"),
        )
    })?;
    let answer = team::delegate(&state, &run, &body.member, &body.task).await?;
    Ok(Json(json!({ "answer": answer })))
}

#[cfg(test)]
#[path = "team_delegate_tests.rs"]
mod tests;
