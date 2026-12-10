use crate::application::validation::is_valid_uuid_v4;
use crate::domain::{DomainResult, Error};
use crate::presentation::api_results::problem_response;
use axum::extract::{FromRef, FromRequestParts};
use axum::http::{StatusCode, header, request::Parts};
use axum::response::Response;
use chrono::{Duration, Utc};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, decode_header, encode,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct JwtConfig {
    pub issuer: String,
    pub audience: String,
    pub sub: String,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: Option<String>,
    pub jti: Option<String>,
    pub iss: Option<String>,
    pub aud: Option<String>,
    pub exp: usize,
}

#[derive(Debug, Clone)]
pub struct AdminClaims {
    pub user_uuid: String,
    pub level: String,
    pub sub: String,
    pub jti: String,
}

/// Generates a JWT token identical to C# `AuthenticationHandler.GenerateJwtToken`.
pub fn generate_jwt_token(cfg: &JwtConfig, user_uuid: &str, level: &str) -> DomainResult<String> {
    let level_code = if level == "admin" { "a1f8" } else { "0000" };
    let exp_ts = (Utc::now() + Duration::hours(5)).timestamp();
    let exp = usize::try_from(exp_ts)
        .map_err(|_| Error::failure("Auth.TokenExp", "Failed to compute token expiry"))?;

    let claims = JwtClaims {
        sub: Some(cfg.sub.clone()),
        jti: Some(format!("{user_uuid}-{level_code}")),
        iss: Some(cfg.issuer.clone()),
        aud: Some(cfg.audience.clone()),
        exp,
    };

    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(cfg.secret.as_bytes()),
    )
    .map_err(|err| {
        tracing::error!(error = %err, "Failed to sign JWT token");
        Error::failure("Auth.TokenSign", "Failed to generate token")
    })
}

/// Validates an `Authorization` header using the exact contract of C# `JwtBearer` + `TokenValidator`.
#[expect(
    clippy::result_large_err,
    reason = "Axum Rejection/Response return type matches FromRequestParts"
)]
pub fn validate_authorization_header(
    cfg: &JwtConfig,
    auth_header: Option<&str>,
) -> Result<AdminClaims, Response> {
    let raw_token = auth_header
        .and_then(|h| h.split_whitespace().last())
        .map(str::trim)
        .filter(|t| !t.is_empty());

    let Some(token) = raw_token else {
        return Err(problem_response(
            StatusCode::UNAUTHORIZED,
            "Unauthorized",
            "Token Is Missing",
        ));
    };

    let header = decode_header(token)
        .map_err(|_| problem_response(StatusCode::UNAUTHORIZED, "Unauthorized", "Invalid Token"))?;

    if header.alg != Algorithm::HS256 {
        return Err(problem_response(
            StatusCode::EXPECTATION_FAILED,
            "Expectation Failed",
            "Invalid algorithm",
        ));
    }

    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = 0; // Matches C# TokenValidator ClockSkew = TimeSpan.Zero
    validation.validate_exp = true;
    validation.set_issuer(&[cfg.issuer.as_str()]);
    validation.set_audience(&[cfg.audience.as_str()]);

    let token_data = decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(cfg.secret.as_bytes()),
        &validation,
    )
    .map_err(|err| {
        tracing::warn!(error = %err, "JWT validation failed");
        problem_response(StatusCode::UNAUTHORIZED, "Unauthorized", "Invalid Token")
    })?;

    let claims = token_data.claims;

    match claims.sub.as_deref() {
        Some(sub) if !sub.is_empty() && sub == cfg.sub => {}
        _ => {
            return Err(problem_response(
                StatusCode::EXPECTATION_FAILED,
                "Expectation Failed",
                "Invalid sub",
            ));
        }
    }

    let Some(jti) = claims.jti.as_deref().filter(|s| !s.is_empty()) else {
        return Err(problem_response(
            StatusCode::EXPECTATION_FAILED,
            "Expectation Failed",
            "Invalid JTI",
        ));
    };

    let (user_uuid, level) = validate_jti(jti).ok_or_else(|| {
        problem_response(
            StatusCode::EXPECTATION_FAILED,
            "Expectation Failed",
            "Invalid JTI",
        )
    })?;

    Ok(AdminClaims {
        user_uuid,
        level,
        sub: cfg.sub.clone(),
        jti: jti.to_string(),
    })
}

/// Validates C# JTI format `<uuid-v4>-a1f8` (6 hyphen-separated segments, level code `a1f8` == `admin`).
fn validate_jti(jti: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = jti.split('-').collect();
    if parts.len() != 6 {
        return None;
    }
    let uuid_part = parts[..5].join("-");
    if !is_valid_uuid_v4(&uuid_part) {
        return None;
    }
    if parts[5] != "a1f8" {
        return None;
    }
    Some((uuid_part, "admin".to_string()))
}

/// Axum extractor enforcing admin JWT authentication on protected routes.
#[derive(Debug, Clone)]
pub struct AdminAuth(pub AdminClaims);

impl<S> FromRequestParts<S> for AdminAuth
where
    JwtConfig: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let jwt_cfg = JwtConfig::from_ref(state);
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok());
        let claims = validate_authorization_header(&jwt_cfg, auth_header)?;
        Ok(Self(claims))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn test_cfg() -> JwtConfig {
        JwtConfig {
            issuer: "localhost".to_string(),
            audience: "localhost".to_string(),
            sub: "localhost".to_string(),
            secret: "UnpakCBTSecureKey1234567890!@$%#*&^".to_string(),
        }
    }

    #[test]
    fn admin_token_roundtrip_passes() {
        let cfg = test_cfg();
        let uid = Uuid::new_v4().to_string();
        let token = generate_jwt_token(&cfg, &uid, "admin");
        assert!(token.is_ok());
        if let Ok(t) = token {
            let header = format!("Bearer {t}");
            let res = validate_authorization_header(&cfg, Some(&header));
            assert!(res.is_ok());
            if let Ok(claims) = res {
                assert_eq!(claims.user_uuid, uid);
                assert_eq!(claims.level, "admin");
            }
        }
    }

    #[test]
    fn non_admin_jti_returns_417() {
        let cfg = test_cfg();
        let uid = Uuid::new_v4().to_string();
        if let Ok(t) = generate_jwt_token(&cfg, &uid, "user") {
            let header = format!("Bearer {t}");
            let res = validate_authorization_header(&cfg, Some(&header));
            assert!(res.is_err());
            if let Err(resp) = res {
                assert_eq!(resp.status(), StatusCode::EXPECTATION_FAILED);
            }
        }
    }

    #[test]
    fn missing_token_returns_401() {
        let cfg = test_cfg();
        let res = validate_authorization_header(&cfg, None);
        assert!(res.is_err());
        if let Err(resp) = res {
            assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        }
    }
}
