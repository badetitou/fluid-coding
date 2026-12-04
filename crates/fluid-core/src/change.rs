use serde::{Deserialize, Serialize};

/// A Change Brief is generated deterministically from git and the forge. The facts stay inspectable.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChangeBrief {
    #[serde(default = "default_version")]
    pub version: u32,
    pub id: String,
    pub base: String,
    #[serde(default)]
    pub head: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub files: Vec<FileChange>,
    #[serde(default)]
    pub checks: Vec<CheckResult>,
    #[serde(default)]
    pub risk: Risk,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<Intent>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub additions: u32,
    pub deletions: u32,
    #[serde(default)]
    pub binary: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Risk {
    #[serde(default)]
    pub level: RiskLevel,
    #[serde(default)]
    pub factors: Vec<RiskFactor>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RiskLevel {
    #[default]
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RiskFactor {
    pub id: String,
    pub label: String,
    pub weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Intent {
    pub source: IntentSource,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum IntentSource {
    Agent,
    Commit,
    User,
}

impl ChangeBrief {
    pub fn empty(
        base: impl Into<String>,
        head: Option<String>,
        created_at: impl Into<String>,
    ) -> Self {
        let base = base.into();
        let created_at = created_at.into();
        Self {
            version: 1,
            id: format!(
                "cb-{}",
                crate::text::stable_hash(&format!("{base}:{created_at}"))
            ),
            base,
            head,
            created_at,
            files: Vec::new(),
            checks: Vec::new(),
            risk: Risk::default(),
            intent: None,
        }
    }
}

/// Transparent risk: checks first, then weighted factors. No hidden model score.
pub fn assess_risk(checks: &[CheckResult], factors: &[RiskFactor]) -> Risk {
    let has_fail = checks.iter().any(|check| check.status == CheckStatus::Fail);
    let has_warn = checks.iter().any(|check| check.status == CheckStatus::Warn);
    let heavy = factors.iter().any(|factor| factor.weight >= 0.7);
    let level = if has_fail || heavy {
        RiskLevel::High
    } else if has_warn || !factors.is_empty() {
        RiskLevel::Medium
    } else {
        RiskLevel::Low
    };
    Risk {
        level,
        factors: factors.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(status: CheckStatus) -> CheckResult {
        CheckResult {
            id: "c".into(),
            label: "Check".into(),
            status,
            message: None,
            evidence: Vec::new(),
        }
    }

    #[test]
    fn risk_is_explainable_from_checks_and_factors() {
        assert_eq!(assess_risk(&[], &[]).level, RiskLevel::Low);
        assert_eq!(
            assess_risk(&[check(CheckStatus::Warn)], &[]).level,
            RiskLevel::Medium
        );
        assert_eq!(
            assess_risk(&[check(CheckStatus::Fail)], &[]).level,
            RiskLevel::High
        );
        let heavy = RiskFactor {
            id: "cross-layer".into(),
            label: "Cross-layer edge".into(),
            weight: 0.8,
            detail: None,
        };
        assert_eq!(assess_risk(&[], &[heavy]).level, RiskLevel::High);
    }

    #[test]
    fn empty_brief_serializes_null_head() {
        let brief = ChangeBrief::empty("main", None, "2026-11-25T10:00:00Z");
        let json = serde_json::to_string(&brief).expect("serialize");
        assert!(json.contains("\"head\":null"));
        assert!(json.contains("\"head\""));
    }
}
