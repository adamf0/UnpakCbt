use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use unpak_cbt_common::domain::{DomainResult, Error};
use unpak_cbt_common::presentation::sanitize;

/// Prepares a password for DB persistence (Argon2id hash when `hash_passwords = true`,
/// raw password when `false` for compatibility with external tools reading legacy `user` table).
pub fn prepare_stored_password(raw_password: &str, hash_passwords: bool) -> DomainResult<String> {
    if !hash_passwords {
        return Ok(raw_password.to_string());
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(raw_password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|err| {
            tracing::error!(error = %err, "Argon2id password hashing failed");
            Error::failure("Account.PasswordHash", "Failed to hash password")
        })
}

/// Verifies a login password against:
/// 1. Argon2id PHC string (`$argon2...`)
/// 2. Exact legacy plaintext
/// 3. Legacy C# `Sanitizer.Sanitize`-encoded plaintext (e.g. `&` -> `&amp;`)
pub fn verify_password(raw_password: &str, stored_password: &str) -> bool {
    if stored_password.starts_with("$argon2") {
        let Ok(parsed_hash) = PasswordHash::new(stored_password) else {
            return false;
        };
        let argon2 = Argon2::default();
        return argon2
            .verify_password(raw_password.as_bytes(), &parsed_hash)
            .is_ok();
    }

    if stored_password == raw_password {
        return true;
    }

    let legacy_sanitized = sanitize(raw_password);
    stored_password == legacy_sanitized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_argon2_plaintext_and_legacy_sanitized() {
        let hashed = prepare_stored_password("Admin@123&", true);
        assert!(hashed.is_ok());
        if let Ok(h) = hashed {
            assert!(h.starts_with("$argon2"));
            assert!(verify_password("Admin@123&", &h));
            assert!(!verify_password("Wrong@123", &h));
        }

        assert!(verify_password("Admin@123&", "Admin@123&"));
        assert!(verify_password("Admin@123&", "Admin@123&amp;"));
    }
}
