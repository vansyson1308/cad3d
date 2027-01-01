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

pub fn now() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    iso(since.map_or(0, |d| d.as_secs()))
}

#[cfg(test)]
mod tests {
    use super::iso;

    #[test]
    fn dates_are_right_across_a_leap_day() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(951_782_399), "2000-02-28T23:59:59Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso(1_798_000_245), "2026-12-23T04:30:45Z");
    }
}
