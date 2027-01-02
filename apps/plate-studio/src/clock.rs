//! The time as text. The only clock the app reads; nothing about a shape depends on it.

use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since 1970 as `2026-12-23T03:04:05Z`.
pub fn iso(seconds: u64) -> String {
    // Days to a civil date, after H. Hinnant, "chrono-compatible low-level date algorithms", 2013.
    let (days, s) = (seconds / 86_400, seconds % 86_400);
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// Whether `text` is written as [`iso`] writes a time.
pub fn is_iso(text: &str) -> bool {
    let like = "0000-00-00T00:00:00Z".bytes();
    text.len() == like.len()
        && text.bytes().zip(like).all(|(c, l)| match l {
            b'0' => c.is_ascii_digit(),
            l => c == l,
        })
}

pub fn now() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    iso(since.map_or(0, |d| d.as_secs()))
}

#[cfg(test)]
mod tests {
    use super::{is_iso, iso, now};

    #[test]
    fn dates_are_right_across_a_leap_day() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(951_782_399), "2000-02-28T23:59:59Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso(1_798_000_245), "2026-12-23T04:30:45Z");
    }

    #[test]
    fn a_time_is_told_from_other_text() {
        assert!(is_iso("2026-12-23T04:30:45Z") && is_iso(&now()));
        for no in [
            "",
            "2026-12-23",
            "2026-12-23T04:30:45+",
            "2026-12-23 04:30:45Z",
            "hôm qua",
        ] {
            assert!(!is_iso(no), "{no}");
        }
    }
}
