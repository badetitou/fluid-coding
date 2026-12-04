//! Persistent public account metadata plus token files. Secrets never enter response types.

use super::{ForgeService, UNKNOWN_ACCOUNT, forge_error};
use fluid_core::{
    ForgeAccount, ForgeAccountInput, ForgeAuthMethod, ForgeCredentials, ForgeKind, PluginError,
    validate_account_input, validate_base_url,
};
use std::{
    collections::BTreeMap,
    fmt, fs,
    io::Write,
    path::{Path, PathBuf},
};

const ACCOUNTS_FILE: &str = "accounts.json";
const TOKENS_DIR: &str = "tokens";

#[derive(Clone)]
pub(super) struct StoredAccount {
    pub(super) public: ForgeAccount,
    pub(super) token: String,
}
impl StoredAccount {
    /// What a plugin gets for one call: the account's address and token, nothing else.
    pub(super) fn credentials(&self) -> ForgeCredentials {
        ForgeCredentials {
            account_id: self.public.id.clone(),
            kind: self.public.kind,
            base_url: self.public.base_url.clone(),
            token: self.token.clone(),
        }
    }
}

impl fmt::Debug for StoredAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredAccount")
            .field("public", &self.public)
            .field("token", &"***")
            .finish()
    }
}

fn valid_account_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}
pub(super) fn check_account_id(id: &str) -> Result<(), PluginError> {
    valid_account_id(id)
        .then_some(())
        .ok_or_else(|| forge_error("invalid account id"))
}
pub(super) fn next_account_id(
    accounts: &BTreeMap<String, StoredAccount>,
    kind: ForgeKind,
) -> Result<String, PluginError> {
    let prefix = kind.account_prefix();
    (1usize..)
        .map(|sequence| format!("{prefix}{sequence}"))
        .find(|id| !accounts.contains_key(id))
        .ok_or_else(|| forge_error("account id sequence exhausted"))
}
fn token_path(home: &Path, id: &str) -> Result<PathBuf, PluginError> {
    check_account_id(id)?;
    Ok(home.join(TOKENS_DIR).join(format!("{id}.token")))
}

impl ForgeService {
    pub(super) async fn add_account(
        &self,
        input: ForgeAccountInput,
    ) -> Result<ForgeAccount, PluginError> {
        validate_base_url(input.kind, input.base_url.as_deref())?;
        validate_account_input(&input)?;
        let mut accounts = self.accounts.write().await;
        let id = next_account_id(&accounts, input.kind)?;
        let public = ForgeAccount {
            id: id.clone(),
            kind: input.kind,
            label: input.label.trim().into(),
            base_url: input.base_url.clone(),
            username: input.username.trim().into(),
            auth_method: ForgeAuthMethod::Pat,
            scopes: input.scopes.clone(),
        };
        self.write_token(&id, &input.token)?;
        let mut next = accounts.clone();
        next.insert(
            id,
            StoredAccount {
                public: public.clone(),
                token: input.token,
            },
        );
        if let Err(error) = self.save_accounts(&next) {
            let _ = fs::remove_file(token_path(&self.home, &public.id)?);
            return Err(error);
        }
        *accounts = next;
        Ok(public)
    }

    pub(super) async fn remove_account(&self, id: &str) -> Result<(), PluginError> {
        check_account_id(id)?;
        let mut accounts = self.accounts.write().await;
        let mut next = accounts.clone();
        if next.remove(id).is_none() {
            return Err(forge_error(UNKNOWN_ACCOUNT));
        }
        self.save_accounts(&next)?;
        match fs::remove_file(token_path(&self.home, id)?) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(forge_error("could not remove forge token")),
        }
        *accounts = next;
        Ok(())
    }

    pub(super) fn write_token(&self, id: &str, token: &str) -> Result<(), PluginError> {
        let directory = self.home.join(TOKENS_DIR);
        fs::create_dir_all(&directory).map_err(|error| {
            forge_error(&format!(
                "could not create forge secret store at {}: {error}",
                directory.display()
            ))
        })?;
        restrict_dir(&directory);
        let path = token_path(&self.home, id)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|_| forge_error("could not store forge token"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                .map_err(|_| forge_error("could not secure forge token"))?;
        }
        file.write_all(token.as_bytes())
            .map_err(|_| forge_error("could not store forge token"))
    }

    pub(super) fn save_accounts(
        &self,
        accounts: &BTreeMap<String, StoredAccount>,
    ) -> Result<(), PluginError> {
        let values: Vec<&ForgeAccount> = accounts.values().map(|entry| &entry.public).collect();
        let bytes = serde_json::to_vec_pretty(&values)
            .map_err(|_| forge_error("could not serialize forge accounts"))?;
        fs::create_dir_all(&self.home).map_err(|_| forge_error("could not create forge store"))?;
        let temporary = self.home.join(format!("{ACCOUNTS_FILE}.tmp"));
        fs::write(&temporary, &bytes).map_err(|_| forge_error("could not save forge accounts"))?;
        fs::rename(&temporary, self.home.join(ACCOUNTS_FILE))
            .map_err(|_| forge_error("could not save forge accounts"))
    }
}

#[cfg(unix)]
fn restrict_dir(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
}
#[cfg(not(unix))]
fn restrict_dir(_path: &Path) {}

pub(super) fn load_accounts(home: &Path) -> BTreeMap<String, StoredAccount> {
    let Some(text) = fs::read_to_string(home.join(ACCOUNTS_FILE)).ok() else {
        return BTreeMap::new();
    };
    let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else {
        tracing::warn!("ignoring unreadable forge account metadata");
        return BTreeMap::new();
    };
    values
        .into_iter()
        .filter(|value| value.get("token").is_none())
        .filter_map(|value| serde_json::from_value::<ForgeAccount>(value).ok())
        .filter(|account| valid_account_id(&account.id))
        .filter_map(|account| {
            let token = fs::read_to_string(token_path(home, &account.id).ok()?).ok()?;
            Some((
                account.id.clone(),
                StoredAccount {
                    public: account,
                    token,
                },
            ))
        })
        .collect()
}
