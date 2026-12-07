//! The read-only review state an analysis plugin receives (ADR-0066 section 2): the status of every
//! changed path and the totals, plus the `revision` that keys cached answers. Marks are never exposed
//! (no hash, no time); a plugin cannot write review state.

use serde::{Deserialize, Serialize};

use super::{ReviewStateResponse, ReviewStatus, ReviewTotals};

/// One changed path and where the reviewer stands on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewStateFile {
    pub path: String,
    pub status: ReviewStatus,
}

/// `AnalysisRequest.review_state`: absent when no review target is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewState {
    /// Rises by one per accepted `PUT /api/review/state`; part of the cache key of an answer.
    pub revision: u64,
    pub totals: ReviewTotals,
    pub files: Vec<ReviewStateFile>,
}

impl From<&ReviewStateResponse> for ReviewState {
    fn from(response: &ReviewStateResponse) -> Self {
        Self {
            revision: response.revision,
            totals: response.totals,
            files: response
                .files
                .iter()
                .map(|file| ReviewStateFile {
                    path: file.path.clone(),
                    status: file.status,
                })
                .collect(),
        }
    }
}
