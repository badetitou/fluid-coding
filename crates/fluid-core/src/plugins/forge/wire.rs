//! Forge request/response enums and their tagged wire encoding.

use super::types::*;
use serde::{Deserialize, Serialize, Serializer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeRequest {
    ListAccounts,
    AddAccount(ForgeAccountInput),
    RemoveAccount {
        id: String,
    },
    ListReviews {
        account_id: String,
        state: Option<ForgeReviewState>,
    },
    GetReview {
        account_id: String,
        id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeResponse {
    Accounts(Vec<ForgeAccount>),
    Account(ForgeAccount),
    Removed { id: String },
    Reviews(Vec<ForgeReviewSummary>),
    Review(ForgeReviewDetail),
}

// Serde needs map-shaped variants for an internally tagged enum. The public enums keep their
// newtype variants; these private wire enums carry the documented `kind` tag instead. A newtype
// holding a Vec cannot be internally tagged, and `AddAccount` would collide with the input's own
// `kind` field if it were flattened.
#[derive(Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum ForgeRequestWire {
    ListAccounts,
    AddAccount {
        input: ForgeAccountInput,
    },
    RemoveAccount {
        id: String,
    },
    ListReviews {
        account_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<ForgeReviewState>,
    },
    GetReview {
        account_id: String,
        id: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum ForgeResponseWire {
    Accounts { accounts: Vec<ForgeAccount> },
    Account { account: ForgeAccount },
    Removed { id: String },
    Reviews { reviews: Vec<ForgeReviewSummary> },
    Review { review: ForgeReviewDetail },
}

impl Serialize for ForgeRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match self {
            Self::ListAccounts => ForgeRequestWire::ListAccounts,
            Self::AddAccount(input) => ForgeRequestWire::AddAccount {
                input: input.clone(),
            },
            Self::RemoveAccount { id } => ForgeRequestWire::RemoveAccount { id: id.clone() },
            Self::ListReviews { account_id, state } => ForgeRequestWire::ListReviews {
                account_id: account_id.clone(),
                state: *state,
            },
            Self::GetReview { account_id, id } => ForgeRequestWire::GetReview {
                account_id: account_id.clone(),
                id: id.clone(),
            },
        };
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ForgeRequest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match ForgeRequestWire::deserialize(deserializer)? {
            ForgeRequestWire::ListAccounts => Self::ListAccounts,
            ForgeRequestWire::AddAccount { input } => Self::AddAccount(input),
            ForgeRequestWire::RemoveAccount { id } => Self::RemoveAccount { id },
            ForgeRequestWire::ListReviews { account_id, state } => {
                Self::ListReviews { account_id, state }
            }
            ForgeRequestWire::GetReview { account_id, id } => Self::GetReview { account_id, id },
        })
    }
}

impl Serialize for ForgeResponse {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let wire = match self {
            Self::Accounts(accounts) => ForgeResponseWire::Accounts {
                accounts: accounts.clone(),
            },
            Self::Account(account) => ForgeResponseWire::Account {
                account: account.clone(),
            },
            Self::Removed { id } => ForgeResponseWire::Removed { id: id.clone() },
            Self::Reviews(reviews) => ForgeResponseWire::Reviews {
                reviews: reviews.clone(),
            },
            Self::Review(review) => ForgeResponseWire::Review {
                review: review.clone(),
            },
        };
        wire.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ForgeResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match ForgeResponseWire::deserialize(deserializer)? {
            ForgeResponseWire::Accounts { accounts } => Self::Accounts(accounts),
            ForgeResponseWire::Account { account } => Self::Account(account),
            ForgeResponseWire::Removed { id } => Self::Removed { id },
            ForgeResponseWire::Reviews { reviews } => Self::Reviews(reviews),
            ForgeResponseWire::Review { review } => Self::Review(review),
        })
    }
}
