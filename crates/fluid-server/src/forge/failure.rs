//! Turns a refused forge write into one readable error that carries the forge's own message
//! ("A pull request already exists", "Bad credentials"). The message comes from the response body
//! only: a request URL, header or token is never part of it.

use fluid_core::PluginError;
use serde_json::Value;

use super::forge_error;

const MAX_DETAIL: usize = 300;

/// `status` is the HTTP status of the refused write and `body` its parsed JSON (or `Null`).
pub(super) fn write_failure(status: u16, body: &Value) -> PluginError {
    let detail = detail(body);
    let prefix = match status {
        401 | 403 => "forge refused the request; check account permissions",
        409 | 422 => "forge rejected the request",
        _ => "forge request failed",
    };
    match detail {
        Some(detail) => forge_error(&format!("{prefix}: {detail}")),
        None => forge_error(&format!("{prefix} (HTTP {status})")),
    }
}

fn detail(body: &Value) -> Option<String> {
    let mut parts = Vec::new();
    collect(body.get("message"), &mut parts);
    // GitHub lists the precise reason under `errors`: strings or `{ "message": ... }` objects.
    if let Some(errors) = body.get("errors").and_then(Value::as_array) {
        for error in errors {
            collect(Some(error), &mut parts);
            collect(error.get("message"), &mut parts);
        }
    }
    parts.dedup();
    if parts.is_empty() {
        return None;
    }
    let joined = parts.join(" ");
    let single_line = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(single_line.chars().take(MAX_DETAIL).collect())
}

/// GitLab sends `message` as a string, an array of strings or an object of field errors.
fn collect(value: Option<&Value>, parts: &mut Vec<String>) {
    match value {
        Some(Value::String(text)) if !text.trim().is_empty() => parts.push(text.clone()),
        Some(Value::Array(items)) => items.iter().for_each(|item| collect(Some(item), parts)),
        Some(Value::Object(fields)) if fields.get("message").is_none() => {
            for (name, value) in fields {
                let mut inner = Vec::new();
                collect(Some(value), &mut inner);
                if !inner.is_empty() {
                    parts.push(format!("{name} {}", inner.join(", ")));
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn github_validation_errors_name_the_reason() {
        let body = json!({
            "message": "Validation Failed",
            "errors": [{ "message": "A pull request already exists for badetitou:work." }],
        });
        assert_eq!(
            write_failure(422, &body).to_string(),
            "forge: forge rejected the request: Validation Failed A pull request already exists for badetitou:work."
        );
    }

    #[test]
    fn gitlab_message_arrays_and_objects_are_flattened() {
        let array = json!({ "message": ["Another open merge request already exists: !12"] });
        assert!(
            write_failure(409, &array)
                .to_string()
                .ends_with("already exists: !12")
        );
        let object = json!({ "message": { "base": ["is invalid"] } });
        assert!(
            write_failure(400, &object)
                .to_string()
                .ends_with("base is invalid")
        );
    }

    #[test]
    fn an_empty_body_keeps_the_status() {
        let error = write_failure(401, &Value::Null).to_string();
        assert!(error.contains("check account permissions"));
        assert!(error.contains("HTTP 401"));
    }
}
