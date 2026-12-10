use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;

/// Current wall-clock date/time in the configured application timezone (default `Asia/Jakarta`, WIB).
pub fn now_in_tz(tz: Tz) -> NaiveDateTime {
    Utc::now().with_timezone(&tz).naive_local()
}

/// Current date in the configured application timezone.
pub fn today_in_tz(tz: Tz) -> NaiveDate {
    Utc::now().with_timezone(&tz).date_naive()
}

/// Current UTC timestamp (used for `log_ujian.created_at` and JWT expiration).
pub fn now_utc() -> DateTime<Utc> {
    Utc::now()
}

/// Parses `tanggal` (`yyyy-MM-dd`) + `jam` (`HH:mm`) into a `NaiveDateTime`.
pub fn parse_schedule_datetime(tanggal: &str, jam: &str) -> Option<NaiveDateTime> {
    let combined = format!("{} {}", tanggal.trim(), jam.trim());
    NaiveDateTime::parse_from_str(&combined, "%Y-%m-%d %H:%M").ok()
}

/// Computes positive remaining seconds until `target` in `tz`.
/// Returns `None` if `target` is already in the past.
pub fn ttl_seconds_until(target: NaiveDateTime, tz: Tz) -> Option<u64> {
    let now = now_in_tz(tz);
    let diff = target.signed_duration_since(now).num_seconds();
    u64::try_from(diff).ok().filter(|&s| s > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_schedule_datetime() {
        let dt = parse_schedule_datetime("2025-02-10", "07:00");
        assert!(dt.is_some());
        assert!(parse_schedule_datetime("2025-13-10", "07:00").is_none());
    }
}
