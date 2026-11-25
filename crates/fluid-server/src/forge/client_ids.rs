//! Client ids of the OAuth apps shipped with fluid-coding.
//!
//! A client id is public data: it only names the registered app on the forge. There is deliberately
//! no client secret here — the device flow does not need one, and no token ever reaches the web
//! layer. `FLUID_*` variables remain as overrides for self-managed GitLab instances and local
//! experiments; the bundled ids make sign-in work out of the box in the installed app.

pub(crate) const GITHUB_CLIENT_ID: &str = "Ov23li9SpVU549LuGSFg";
pub(crate) const GITLAB_CLIENT_ID: &str =
    "4f9f5e046d5c023277b2f06cde7a0c65136c665eb5818e409bdbd4ab98290f7f";
pub(crate) const GITLAB_BASE_URL: &str = "https://gitlab.com";

#[cfg(test)]
mod tests {
    use super::{GITHUB_CLIENT_ID, GITLAB_CLIENT_ID};
    use crate::forge::env_or_bundled;

    #[test]
    fn bundled_ids_are_present() {
        assert!(!GITHUB_CLIENT_ID.trim().is_empty());
        assert!(!GITLAB_CLIENT_ID.trim().is_empty());
    }

    #[test]
    fn bundled_id_is_used_without_an_override() {
        assert_eq!(
            env_or_bundled("FLUID_TEST_MISSING_CLIENT_ID", GITHUB_CLIENT_ID).as_deref(),
            Some(GITHUB_CLIENT_ID)
        );
    }
}
