use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::Instant;
use tokio::sync::Semaphore;

use crate::{
    errors::AppError,
    models::{User, Workspace, WorkspaceType},
    rate_limit::LoginLimiter,
    repositories::{sessions, users, workspaces},
    validation::{invalid, validate_name},
};

const SESSION_TOKEN_BYTES: usize = 32;
const MAX_EMAIL_CHARS: usize = 255;
const MIN_PASSWORD_CHARS: usize = 8;
const MAX_PASSWORD_CHARS: usize = 128;

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn invalid_credentials() -> AppError {
    AppError::Unauthorized("Invalid credentials".to_string())
}

fn normalize_email(email: &str) -> Result<String, AppError> {
    let email = email.trim().to_lowercase();
    let well_formed = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && !domain.contains('@')
            && domain.contains('.')
            && domain.split('.').all(|label| !label.is_empty())
    });
    if !well_formed
        || email.chars().count() > MAX_EMAIL_CHARS
        || email.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(invalid("email", "Email address is invalid"));
    }
    Ok(email)
}

fn validate_password(password: &str) -> Result<(), AppError> {
    if !(MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&password.chars().count()) {
        return Err(invalid("password", "Password must be 8 to 128 characters"));
    }
    Ok(())
}

/// Each Argon2 run needs about 19 MiB, so a flood of logins must queue here
/// instead of exhausting memory.
static HASHING_SLOTS: Semaphore = Semaphore::const_new(2);

/// Argon2 is CPU-bound, so it runs outside the async worker threads.
async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let _slot = HASHING_SLOTS
        .acquire()
        .await
        .map_err(|e| AppError::Internal(format!("password queue closed: {e}")))?;
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(format!("password task failed: {e}")))?
}

async fn hash_password(password: String) -> Result<String, AppError> {
    run_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|e| AppError::Internal(format!("password hashing failed: {e}")))
    })
    .await
}

async fn verify_password(password: String, hash: String) -> Result<(), AppError> {
    run_blocking(move || {
        let parsed = PasswordHash::new(&hash)
            .map_err(|e| AppError::Internal(format!("stored password hash is invalid: {e}")))?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .map_err(|_| invalid_credentials())
    })
    .await
}

/// The raw token goes only into the cookie; the database stores this hash.
fn hash_token(token: &str) -> String {
    hex_encode(&Sha256::digest(token.as_bytes()))
}

fn generate_session_token() -> Result<String, AppError> {
    let mut bytes = [0u8; SESSION_TOKEN_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|e| AppError::Internal(format!("secure random failed: {e}")))?;
    Ok(hex_encode(&bytes))
}

fn session_expiry(ttl_hours: i64) -> DateTime<Utc> {
    Utc::now() + Duration::hours(ttl_hours)
}

fn registration_closed() -> AppError {
    AppError::Forbidden("Registration is closed".to_string())
}

/// Sets a new password from the command line, for owners who are locked out.
pub async fn reset_password(pool: &PgPool, email: &str, password: String) -> Result<(), AppError> {
    let email = normalize_email(email)?;
    validate_password(&password)?;
    let hash = hash_password(password).await?;
    if !users::set_password(pool, &email, &hash).await? {
        return Err(AppError::NotFound("No user has this email".to_string()));
    }
    Ok(())
}

/// Creates the user, both workspaces, default categories, and a session
/// atomically. Returns the raw session token for the cookie.
pub async fn register(
    pool: &PgPool,
    name: &str,
    email: &str,
    password: String,
    ttl_hours: i64,
    open_to_everyone: bool,
) -> Result<(User, Vec<Workspace>, String), AppError> {
    if !open_to_everyone && users::any_exist(pool).await? {
        return Err(registration_closed());
    }
    let name = validate_name(name)?;
    let email = normalize_email(email)?;
    validate_password(&password)?;
    let password_hash = hash_password(password).await?;
    let token = generate_session_token()?;

    // Dropping the transaction on any early return rolls it back.
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    if !open_to_everyone {
        users::lock_registration(&mut *tx).await?;
        if users::any_exist(&mut *tx).await? {
            return Err(registration_closed());
        }
    }

    let user = users::create(&mut *tx, name, &email, &password_hash).await?;

    let mut created = Vec::with_capacity(2);
    for (name, kind) in [
        ("Pribadi", WorkspaceType::Personal),
        ("Usaha", WorkspaceType::Business),
    ] {
        let workspace = workspaces::create_with_owner(&mut tx, name, kind, user.id).await?;
        workspaces::create_default_categories(&mut tx, workspace.id, kind).await?;
        created.push(workspace);
    }

    sessions::create(
        &mut *tx,
        user.id,
        &hash_token(&token),
        session_expiry(ttl_hours),
    )
    .await?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok((user, created, token))
}

/// Returns the user and the raw session token for the cookie.
pub async fn login(
    pool: &PgPool,
    limiter: &LoginLimiter,
    email: &str,
    password: String,
    ttl_hours: i64,
) -> Result<(User, String), AppError> {
    let email = normalize_email(email).map_err(|_| invalid_credentials())?;
    limiter.attempt(&email, Instant::now())?;

    let Some(user) = users::find_by_email(pool, &email).await? else {
        // Spend the same Argon2 cost so timing does not reveal unknown emails.
        hash_password(password).await?;
        return Err(invalid_credentials());
    };
    verify_password(password, user.password_hash.clone()).await?;
    limiter.reset(&email);

    sessions::delete_expired_for_user(pool, user.id).await?;

    let token = generate_session_token()?;
    sessions::create(
        pool,
        user.id,
        &hash_token(&token),
        session_expiry(ttl_hours),
    )
    .await?;

    Ok((user, token))
}

/// Resolves a raw session token to its user, rejecting expired sessions.
pub async fn authenticate(pool: &PgPool, token: &str) -> Result<User, AppError> {
    let unauthorized = || AppError::Unauthorized("Invalid or expired session".to_string());

    let user_id = sessions::touch_active(pool, &hash_token(token))
        .await?
        .ok_or_else(unauthorized)?;
    users::find_by_id(pool, user_id)
        .await?
        .ok_or_else(unauthorized)
}

/// Revokes the session. Unknown tokens are fine, so logout is idempotent.
pub async fn logout(pool: &PgPool, token: &str) -> Result<(), AppError> {
    sessions::delete_by_token_hash(pool, &hash_token(token)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_is_normalized_and_validated() {
        assert_eq!(normalize_email("  A@X.Com ").unwrap(), "a@x.com");
        for bad in [
            "",
            "a",
            "@x.com",
            "a@",
            "a@x",
            "a@x..com",
            "a@b@x.com",
            "a b@x.com",
            "a\0@x.com",
        ] {
            assert!(normalize_email(bad).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn name_and_password_limits() {
        assert_eq!(validate_name(" Budi ").unwrap(), "Budi");
        assert!(validate_name("  ").is_err());
        assert!(validate_name("a\0b").is_err());
        assert!(validate_name(&"é".repeat(100)).is_ok());
        assert!(validate_name(&"a".repeat(101)).is_err());
        assert!(validate_password("1234567").is_err());
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password(&"a".repeat(129)).is_err());
    }
}
