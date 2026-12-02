use sha2::{Digest, Sha256};

use super::{MarketplaceError, MarketplaceErrorCode};

/// Lowercase hex SHA-256 of `bytes`: the checksum format the catalog stores.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Whether `value` is a catalog checksum: 64 lowercase hex digits.
pub(crate) fn valid_checksum(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Refuses bytes whose SHA-256 is not the catalog's checksum. Install calls this before writing
/// anything, so a changed or truncated download never reaches `.fluid/plugins/`.
pub fn verify_checksum(bytes: &[u8], expected: &str) -> Result<(), MarketplaceError> {
    let actual = sha256_hex(bytes);
    if actual == expected {
        Ok(())
    } else {
        Err(MarketplaceError::new(
            MarketplaceErrorCode::ChecksumMismatch,
            format!("checksum mismatch: the catalog expects {expected}, the download is {actual}"),
        ))
    }
}
