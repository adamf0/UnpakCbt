use regex::Regex;
use std::sync::LazyLock;

const BLACKLIST_TAGS: &[&str] = &[
    "script", "iframe", "object", "embed", "applet", "meta", "link", "style", "form", "input",
    "button", "textarea", "select", "option", "frame", "frameset", "ilayer", "layer", "bgsound",
    "title", "base", "svg", "math", "marquee", "blink", "body", "html", "head", "xml",
];

const BLACKLIST_ATTRS: &[&str] = &[
    "onload",
    "onerror",
    "onclick",
    "onmouseover",
    "onmouseout",
    "onmouseenter",
    "onmouseleave",
    "onfocus",
    "onblur",
    "onchange",
    "onsubmit",
    "onreset",
    "onkeydown",
    "onkeyup",
    "onkeypress",
    "onmousedown",
    "onmouseup",
    "onmousemove",
    "oncontextmenu",
    "ondblclick",
    "ondrag",
    "ondrop",
    "href",
    "src",
    "background",
    "style",
    "data",
    "formaction",
    "action",
];

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    let joined = BLACKLIST_TAGS.join("|");
    Regex::new(&format!(r"(?i)</?\s*(?:{joined})\b[^>]*>")).expect("static tag regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static ATTR_RE: LazyLock<Regex> = LazyLock::new(|| {
    let joined = BLACKLIST_ATTRS.join("|");
    Regex::new(&format!(r#"(?i)\b(?:{joined})\s*=\s*(?:'[^']*'|"[^"]*")"#,))
        .expect("static attr regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static PROTOCOL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:javascript|data|vbscript|file|ftp|mailto)\b:")
        .expect("static protocol regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static PHP_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<\?(?:php|=).*?\?>").expect("static php regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static ASP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<%.*?%>").expect("static asp regex must compile"));

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static SQL_KEYWORD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:SELECT|INSERT|UPDATE|DELETE|DROP|CREATE|ALTER|TRUNCATE)\b")
        .expect("static sql keyword regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static CMD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:echo|ls|cat|rm|mv|cp|chmod|chown|wget|curl|bash|sh|eval)\b")
        .expect("static command regex must compile")
});

#[expect(
    clippy::expect_used,
    reason = "INFALLIBLE: compile-time constant regex patterns"
)]
static LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:http|https)://[^\s<>]+").expect("static link regex must compile")
});

fn html_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Rust port of `UnpakCbt.Common.Presentation.Security.Sanitizer.Sanitize`.
/// Note: Per ADR-004, NEVER used destructively on new passwords; retained for non-password
/// text inputs and legacy password compatibility fallback during authentication.
pub fn sanitize(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }
    let s = TAG_RE.replace_all(input, "");
    let s = ATTR_RE.replace_all(&s, "");
    let s = PROTOCOL_RE.replace_all(&s, "");
    let s = PHP_RE.replace_all(&s, "");
    let s = SQL_KEYWORD_RE.replace_all(&s, "");
    let s = CMD_RE.replace_all(&s, "");
    let s = ASP_RE.replace_all(&s, "");
    let s = LINK_RE.replace_all(&s, "");
    html_encode(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_xss_and_html_encodes() {
        assert_eq!(sanitize("<script>alert(1)</script>hello"), "alert(1)hello");
        assert_eq!(sanitize("a & b"), "a &amp; b");
        assert_eq!(sanitize(""), "");
    }
}
