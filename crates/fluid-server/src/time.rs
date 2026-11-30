use std::time::{SystemTime, UNIX_EPOCH};

/// Current UTC time without pulling a date library into the binary.
pub(crate) fn now_iso() -> String {
    iso_at(now_unix())
}

/// Seconds since the Unix epoch.
pub(crate) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// RFC 3339 UTC rendering of a Unix timestamp.
pub(crate) fn iso_at(seconds: u64) -> String {
    fluid_core::utc_timestamp(seconds as i64)
}

#[cfg(test)]
mod tests {
    use super::iso_at;

    #[test]
    fn renders_known_timestamps() {
        assert_eq!(iso_at(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_at(1_795_771_500), "2026-11-27T09:25:00Z");
    }
}
