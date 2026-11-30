use std::time::{SystemTime, UNIX_EPOCH};

/// Current UTC time without pulling a date library into the binary.
pub(crate) fn now_iso() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    fluid_core::utc_timestamp(seconds)
}
