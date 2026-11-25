include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

pub(crate) fn all() -> &'static [EmbeddedAsset] {
    ASSETS
}

/// Stable FNV-1a fingerprint of every embedded path and byte.
pub(crate) fn fingerprint() -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for asset in all() {
        mix(&mut hash, asset.path.as_bytes());
        mix(&mut hash, &(asset.bytes.len() as u64).to_le_bytes());
        mix(&mut hash, asset.bytes);
    }
    format!("{hash:016x}")
}

fn mix(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable_and_content_sensitive() {
        let seed = 0xcbf2_9ce4_8422_2325_u64;

        let mut first = seed;
        mix(&mut first, b"index.html");
        let mut repeat = seed;
        mix(&mut repeat, b"index.html");
        assert_eq!(first, repeat);

        let mut other_path = seed;
        mix(&mut other_path, b"other.html");
        assert_ne!(first, other_path);

        let mut hello = first;
        mix(&mut hello, b"hello");
        let mut world = first;
        mix(&mut world, b"world");
        assert_ne!(hello, world);
    }
}
