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
    const SECONDS_PER_DAY: i64 = 86_400;
    let seconds = seconds as i64;
    let days = seconds.div_euclid(SECONDS_PER_DAY);
    let within_day = seconds.rem_euclid(SECONDS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        within_day / 3_600,
        (within_day % 3_600) / 60,
        within_day % 60
    )
}

/// Howard Hinnant's civil-from-days algorithm; `days` is count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (year + i64::from(month <= 2), month, day)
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
