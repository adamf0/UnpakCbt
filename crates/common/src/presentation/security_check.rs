use crate::domain::{DomainResult, Error};
use regex::Regex;
use std::sync::LazyLock;
use uuid::Uuid;

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex literal"
)]
static INVALID_CHARS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\p{Cf}\p{Cn}\p{Co}\u{200B}\u{200C}\u{200D}\u{2060}]")
        .expect("static invalid chars regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex literal"
)]
static HOMOGLYPH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[𝟘𝟢🄀Ｏ⓪🯰𝟙𝟣🄁𝟏⓵１𝟚𝟤🄂𝟐⓶２𝟛𝟥🄃𝟑⓷３𝟜𝟦🄄𝟒⓸４𝟝𝟧🄅𝟓⓹５𝟞𝟨🄆𝟔⓺６𝟟𝟩🄇𝟕⓻７𝟠𝟪🄈𝟖⓼８𝟡𝟫🄉𝟗⓽９˗‐‑‒–—―а𝖆𝒂𝓪𝗮𝚊]",
    )
    .expect("static homoglyph regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex literal"
)]
static GUID_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[{(]?[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}[)}]?$",
    )
    .expect("static guid regex must compile")
});

/// Matches C# `SecurityCheck.NotContainInvalidCharacters` safely (no NRE on empty).
pub fn not_contain_invalid_characters(input: &str) -> bool {
    if input.is_empty() {
        return true;
    }
    !INVALID_CHARS_RE.is_match(input) && !HOMOGLYPH_RE.is_match(input)
}

/// Matches C# `SecurityCheck.isValidGuid` (any UUID version, optional braces/parens).
pub fn is_valid_guid(input: &str) -> bool {
    GUID_RE.is_match(input)
}

/// Validates a string field does not contain invalid/homoglyph characters.
pub fn validate_no_invalid_chars(value: &str, error_message: &str) -> DomainResult<()> {
    if !not_contain_invalid_characters(value) {
        return Err(Error::problem("Request.Invalid", error_message));
    }
    Ok(())
}

/// Shared presentation helper checking invalid chars + GUID syntax and parsing to `Uuid`.
pub fn parse_guid_param(raw: &str, field_name: &str) -> DomainResult<Uuid> {
    if !not_contain_invalid_characters(raw) {
        return Err(Error::problem(
            "Request.Invalid",
            format!("{field_name} mengandung karakter berbahaya"),
        ));
    }
    if !is_valid_guid(raw) {
        return Err(Error::problem(
            "Request.Invalid",
            format!("{field_name} harus Guid format"),
        ));
    }
    let cleaned = raw.trim_matches(|c| matches!(c, '{' | '}' | '(' | ')'));
    Uuid::parse_str(cleaned)
        .map_err(|_| Error::problem("Request.Invalid", format!("{field_name} harus Guid format")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_zero_width_and_homoglyphs() {
        assert!(not_contain_invalid_characters(
            "fcd521e7-d99f-4d83-ba99-7eb73e3dbc31"
        ));
        assert!(!not_contain_invalid_characters("abc\u{200B}def"));
        assert!(!not_contain_invalid_characters("аbc")); // Cyrillic 'а'
        assert!(not_contain_invalid_characters(""));
    }

    #[test]
    fn parses_guid_with_braces() {
        let parsed = parse_guid_param("{fcd521e7-d99f-4d83-ba99-7eb73e3dbc31}", "Id");
        assert!(parsed.is_ok());
        let bad = parse_guid_param("invalid", "Id");
        assert!(bad.is_err());
    }
}
