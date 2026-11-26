//! Shared persistence for accounts established by an OAuth device flow.

use fluid_core::{ForgeAccount, ForgeAuthMethod, ForgeKind, PluginError};

use super::{ForgeService, StoredAccount, next_account_id};

impl ForgeService {
    pub(super) async fn store_oauth_account(
        &self,
        kind: ForgeKind,
        label: &str,
        base_url: Option<String>,
        username: String,
        scopes: Vec<String>,
        token: &str,
    ) -> Result<ForgeAccount, PluginError> {
        let mut accounts = self.accounts.write().await;
        let existing = accounts
            .values()
            .find(|entry| {
                entry.public.kind == kind
                    && entry.public.auth_method == ForgeAuthMethod::OAuthDevice
                    && entry.public.username == username
                    && entry.public.base_url == base_url
            })
            .map(|entry| entry.public.id.clone());
        let id = match existing {
            Some(id) => id,
            None => next_account_id(&accounts, kind)?,
        };
        let public = ForgeAccount {
            id: id.clone(),
            kind,
            label: label.into(),
            base_url,
            username,
            auth_method: ForgeAuthMethod::OAuthDevice,
            scopes,
        };
        self.write_token(&id, token)?;
        accounts.insert(
            id,
            StoredAccount {
                public: public.clone(),
                token: token.into(),
            },
        );
        self.save_accounts(&accounts)?;
        Ok(public)
    }
}
