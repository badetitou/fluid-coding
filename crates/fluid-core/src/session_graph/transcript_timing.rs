//! Real tool-call times for transcript spans (#398): RFC 3339 strings from the stored chat to epoch ms.
//!
//! Pure parsing of a given string; the core reads no clock.

/// Span attribute: `recorded` when the call has a start and an end, `no-end` when it has a start only.
/// A span with neither carries no such attribute and keeps its synthetic order.
pub const TIMING_ATTRIBUTE: &str = "fluid.timing";
pub const TIMING_RECORDED: &str = "recorded";
pub const TIMING_NO_END: &str = "no-end";

/// Milliseconds since the Unix epoch for `YYYY-MM-DDTHH:MM:SS[.fff](Z|+HH:MM|-HH:MM)`; `None` for
/// anything else, so a malformed stored time falls back to the no-timing state.
pub fn parse_rfc3339_ms(text: &str) -> Option<i64> {
    let b = text.trim().as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') {
        return None;
    }
    if b[13] != b':' || b[16] != b':' {
        return None;
    }
    let year = num(b, 0, 4)?;
    let (month, day) = (num(b, 5, 2)?, num(b, 8, 2)?);
    let (hour, minute, second) = (num(b, 11, 2)?, num(b, 14, 2)?, num(b, 17, 2)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let mut at = 19;
    let mut millis = 0;
    if b[at] == b'.' {
        let digits = b[at + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits == 0 {
            return None;
        }
        for i in 0..3 {
            millis = millis * 10
                + b.get(at + 1 + i)
                    .filter(|_| i < digits)
                    .map_or(0, |c| i64::from(c - b'0'));
        }
        at += 1 + digits;
    }
    let offset = match b.get(at)? {
        b'Z' | b'z' if at + 1 == b.len() => 0,
        sign @ (b'+' | b'-') if at + 6 == b.len() && b[at + 3] == b':' => {
            let minutes = num(b, at + 1, 2)? * 60 + num(b, at + 4, 2)?;
            if *sign == b'+' { minutes } else { -minutes }
        }
        _ => return None,
    };
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second
        - offset * 60;
    seconds.checked_mul(1000)?.checked_add(millis)
}

fn num(b: &[u8], from: usize, len: usize) -> Option<i64> {
    b.get(from..from + len)?.iter().try_fold(0i64, |acc, c| {
        c.is_ascii_digit().then(|| acc * 10 + i64::from(c - b'0'))
    })
}

/// Days since 1970-01-01 of a civil date (Howard Hinnant), the inverse of `utc_timestamp`'s helper.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utc_offset_and_fraction() {
        assert_eq!(parse_rfc3339_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_rfc3339_ms("2026-12-02T10:00:01.250Z"),
            Some(1_796_205_601_250)
        );
        assert_eq!(
            parse_rfc3339_ms("2026-12-02T12:00:01+02:00"),
            parse_rfc3339_ms("2026-12-02T10:00:01Z")
        );
    }

    #[test]
    fn rejects_malformed_times() {
        for text in [
            "",
            "yesterday",
            "2026-12-02",
            "2026-13-02T10:00:00Z",
            "2026-12-02T10:00:00",
        ] {
            assert_eq!(parse_rfc3339_ms(text), None, "{text}");
        }
    }
}
