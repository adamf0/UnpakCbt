use chrono::{NaiveDate, NaiveTime};
use regex::Regex;
use std::sync::LazyLock;
use uuid::Uuid;

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex literal"
)]
static UUID_V4_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
        .expect("static UUID v4 regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex literal"
)]
static SPECIAL_CHAR_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"[!@#$%^&*()_+\-=\[\]{}|;:'",.<>?/\\]"#)
        .expect("static special-char regex must compile")
});

/// Matches C# FluentValidation `BeValidGuidV4` (strict UUID version 4, RFC 4122 variant).
pub fn is_valid_uuid_v4(value: &str) -> bool {
    UUID_V4_RE.is_match(value)
}

/// Checks whether a parsed `Uuid` is non-nil and strictly UUID v4.
pub fn is_uuid_v4(value: Uuid) -> bool {
    !value.is_nil() && is_valid_uuid_v4(&value.to_string())
}

/// Matches C# `DateTime.TryParseExact(tanggal, "yyyy-MM-dd", ...)`.
pub fn is_valid_date_yyyy_mm_dd(value: &str) -> bool {
    value.len() == 10 && NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok()
}

/// Matches C# `TimeSpan.TryParseExact(waktu, "hh\\:mm", ...)` (strict 24-hour `HH:mm`).
pub fn is_valid_time_hh_mm(value: &str) -> bool {
    value.len() == 5 && NaiveTime::parse_from_str(value, "%H:%M").is_ok()
}

/// Matches C# `Account` password special-character rule.
pub fn has_special_char(value: &str) -> bool {
    SPECIAL_CHAR_RE.is_match(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_v4_validation() {
        assert!(is_valid_uuid_v4("fcd521e7-d99f-4d83-ba99-7eb73e3dbc31"));
        assert!(!is_valid_uuid_v4("00000000-0000-0000-0000-000000000000"));
        assert!(!is_valid_uuid_v4("fcd521e7-d99f-1d83-ba99-7eb73e3dbc31"));
        assert!(!is_valid_uuid_v4("not-a-uuid"));
    }

    #[test]
    fn date_and_time_validation() {
        assert!(is_valid_date_yyyy_mm_dd("2025-02-10"));
        assert!(!is_valid_date_yyyy_mm_dd("2025-2-10"));
        assert!(!is_valid_date_yyyy_mm_dd("2025-02-30"));
        assert!(is_valid_time_hh_mm("07:00"));
        assert!(is_valid_time_hh_mm("23:59"));
        assert!(!is_valid_time_hh_mm("7:00"));
        assert!(!is_valid_time_hh_mm("24:00"));
    }
}
