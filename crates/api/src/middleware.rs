use axum::body::Body;
use axum::http::{HeaderName, HeaderValue, Method, Request, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use std::any::Any;
use unpak_cbt_common::presentation::problem_response;

/// Mirrors `UnpakCbt.Api.Middleware.UserAgentMiddleware`.
/// Rejects requests missing or with empty `User-Agent` header (except CORS preflight `OPTIONS`).
pub async fn user_agent_middleware(req: Request<Body>, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        return next.run(req).await;
    }

    let has_ua = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    if !has_ua {
        return problem_response(StatusCode::BAD_REQUEST, "Bad Request", "Unknown User-Agent");
    }

    next.run(req).await
}

/// Mirrors `UnpakCbt.Api.Middleware.SecurityHeadersMiddleware` with C# bugs fixed:
/// - Removes server fingerprinting headers (`X-Powered-By`, `Server`)
/// - Sets security headers WITHOUT clobbering `Access-Control-Allow-Origin` or `Content-Type`.
pub async fn security_headers_middleware(req: Request<Body>, next: Next) -> Response {
    let mut response = next.run(req).await;
    let headers = response.headers_mut();

    headers.remove("x-powered-by");
    headers.remove("x-aspnet-version");
    headers.remove(header::SERVER);

    let static_headers: [(HeaderName, HeaderValue); 9] = [
        (
            HeaderName::from_static("x-dns-prefetch-control"),
            HeaderValue::from_static("off"),
        ),
        (
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ),
        (
            HeaderName::from_static("x-xss-protection"),
            HeaderValue::from_static("1; mode=block"),
        ),
        (
            HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ),
        (
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ),
        (
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static("max-age=60; includeSubDomains; preload"),
        ),
        (
            HeaderName::from_static("cross-origin-opener-policy"),
            HeaderValue::from_static("same-origin"),
        ),
        (
            HeaderName::from_static("cross-origin-embedder-policy"),
            HeaderValue::from_static("require-corp"),
        ),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-site"),
        ),
    ];

    for (name, val) in static_headers {
        headers.entry(name).or_insert(val);
    }

    response
}

/// Mirrors `GlobalExceptionHandler` for any unexpected panic (wired via `CatchPanicLayer`).
pub fn panic_handler(err: Box<dyn Any + Send + 'static>) -> Response {
    let details = if let Some(s) = err.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = err.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_string()
    };

    tracing::error!(panic = %details, "Unhandled server panic caught");
    problem_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Server failure",
        "An unexpected error occurred",
    )
}
