//! GitHub CI checks of one commit: check runs first, then commit statuses.

use fluid_core::{ForgeCheck, ForgeCheckStatus, PluginError};

use super::http::{ForgeHttp, array_field, str_field};

/// The checks of a review's head commit, with one placeholder when the forge reports none.
pub(super) async fn load_checks(
    http: &ForgeHttp<'_>,
    project: &str,
    sha: &str,
) -> Result<Vec<ForgeCheck>, PluginError> {
    let checks = load_check_items(http, project, sha).await?;
    Ok(if checks.is_empty() {
        vec![unknown_check()]
    } else {
        checks
    })
}

/// Check runs first, then commit statuses. An empty list means the commit has no checks.
pub(super) async fn load_check_items(
    http: &ForgeHttp<'_>,
    project: &str,
    sha: &str,
) -> Result<Vec<ForgeCheck>, PluginError> {
    if sha.is_empty() || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(Vec::new());
    }
    if let Some(runs) = http
        .get(&format!(
            "/repos/{project}/commits/{sha}/check-runs?per_page=100"
        ))
        .await?
    {
        let checks: Vec<ForgeCheck> = array_field(&runs, "check_runs")
            .iter()
            .map(|run| {
                check(
                    str_field(run, "name"),
                    check_run_status(run),
                    str_field(run, "html_url"),
                )
            })
            .collect();
        if !checks.is_empty() {
            return Ok(checks);
        }
    }
    if let Some(statuses) = http
        .get(&format!(
            "/repos/{project}/commits/{sha}/statuses?per_page=100"
        ))
        .await?
    {
        return Ok(array_field(&statuses, "")
            .iter()
            .map(|status| {
                check(
                    str_field(status, "context"),
                    status_state(status),
                    str_field(status, "target_url"),
                )
            })
            .collect());
    }
    Ok(Vec::new())
}

fn check(name: String, status: ForgeCheckStatus, url: String) -> ForgeCheck {
    ForgeCheck {
        name,
        status,
        url: if url.is_empty() { None } else { Some(url) },
    }
}

fn check_run_status(run: &serde_json::Value) -> ForgeCheckStatus {
    match str_field(run, "conclusion").as_str() {
        // A skipped or neutral run does not block the request: it counts as not failing.
        "success" | "skipped" | "neutral" => ForgeCheckStatus::Passed,
        "failure" | "error" | "timed_out" | "action_required" | "cancelled" => {
            ForgeCheckStatus::Failed
        }
        "" if matches!(
            str_field(run, "status").as_str(),
            "queued" | "in_progress" | "pending"
        ) =>
        {
            ForgeCheckStatus::Pending
        }
        _ => ForgeCheckStatus::Unknown,
    }
}

fn status_state(status: &serde_json::Value) -> ForgeCheckStatus {
    match str_field(status, "state").as_str() {
        "success" => ForgeCheckStatus::Passed,
        "failure" | "error" => ForgeCheckStatus::Failed,
        "pending" => ForgeCheckStatus::Pending,
        _ => ForgeCheckStatus::Unknown,
    }
}

fn unknown_check() -> ForgeCheck {
    ForgeCheck {
        name: "checks".to_string(),
        status: ForgeCheckStatus::Unknown,
        url: None,
    }
}
