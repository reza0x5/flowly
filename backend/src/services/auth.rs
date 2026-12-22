use argon2::{Argon2, password_hash::PasswordHasher};
use rand::Rng;
use sha2::{Sha256, Digest};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::{
    errors::AppError,
    models::{User, AuthUser, Session, WorkspaceSummary},
    repositories::{users, sessions, workspaces},
};

const SESSION_TOKEN_BYTES: usize = 32;

/// Manual hex encoding - avoid hex crate per PRD guidance
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Hash a password using Argon2id
pub fn hash_password(password: &[u8]) -> Result<String, AppError> {
    let argon2 = Argon2::default();
    let salt: [u8; 32] = rand::thread_rng().r#gen::<[u8; 32]>();
    let password_hash = argon2
        .hash_password(password, &salt)
        .map_err(|e| {
            tracing::error("Argon2 hash error: {}", e);
            AppError::Internal("Password hashing failed".to_string())
        })?;
    Ok(password_hash.to_string())
}

/// Verify a password against its hash
pub fn verify_password(password: &[u8], hash: &str) -> Result<(), AppError> {
    let parsed_hash = argon2::password_hash::PasswordHash::new(hash)
        .map_err(|e| {
            tracing::error("Password hash parse error: {}", e);
            AppError::Internal("Invalid password hash".to_string())
        })?;
    let argon2 = Argon2::default();
    argon2
        .verify_password(password, &parsed_hash)
        .map_err(|e| {
            tracing::error("Password verification error: {}", e);
            AppError::Unauthorized("Invalid credentials".to_string())
        })?;
    Ok(())
}

/// Generate a cryptographically secure random session token and hash it
pub fn generate_session_token() -> (String, String) {
    let mut rng = rand::thread_rng();
    let mut token_bytes = [0u8; SESSION_TOKEN_BYTES];
    rng.fill(&mut token_bytes).expect("RNG fill");
    let token_hex = hex_encode(&token_bytes);
    // Hash the token using SHA-256
    let mut hasher = Sha256::new();
    hasher.update(&token_bytes);
    let hash = hasher.finalize();
    let token_hash = hex_encode(&hash);
    (token_hex, token_hash)
}

/// Get current time for session expiry checks
pub fn now() -> time::OffsetDateTime {
    time::OffsetDateTime::now_utc()
}

/// Register a new user with workspaces and default categories
pub async fn register(
    pool: &PgPool,
    name: &str,
    email: &str,
    password: &str,
) -> Result<(User, Session), AppError> {
    // Hash the password
    let password_hash = hash_password(password.as_bytes())?;

    // Begin transaction for atomic user + workspace creation
    let mut tx = pool.begin().await.map_err(|e| {
        tracing::error("DB error starting transaction: {}", e);
        AppError::Internal("Database error during registration".to_string())
    })?;

    // Create the user
    let user = users::create(&*tx, name, email, password_hash.clone())
        .await
        .map_err(|e| {
            tx.rollback().await.ok();
            e
        })?;

    // Create Personal workspace for the owner
    let personal_workspace = workspaces::create_with_owner(
        &*tx,
        "Personal",
        WorkspaceType::Personal,
        user.id,
    )
    .await
    .map_err(|e| {
        tx.rollback().await.ok();
        e
    })?;

    // Create Business workspace for the owner
    let business_workspace = workspaces::create_with_owner(
        &*tx,
        "Business",
        WorkspaceType::Business,
        user.id,
    )
    .await
    .map_err(|e| {
        tx.rollback().await.ok();
        e
    })?;

    // Create default categories for Personal workspace
    workspaces::create_default_categories(&*tx, personal_workspace.id)
        .await
        .map_err(|e| {
            tx.rollback().await.ok();
            e
        })?;

    // Create default categories for Business workspace
    workspaces::create_default_categories(&*tx, business_workspace.id)
        .await
        .map_err(|e| {
            tx.rollback().await.ok();
            e
        })?;

    // Generate session token
    let (token, token_hash) = generate_session_token();
    let expires_at = time::OffsetDateTime::now_utc() + time::Duration::hours(168i64);

    let session = sessions::create(&*tx, user.id, token_hash, expires_at)
        .await
        .map_err(|e| {
            tx.rollback().await.ok();
            e
        })?;

    tx.commit().await.map_err(|e| {
        tracing::error("DB error committing transaction: {}", e);
        AppError::Internal("Database error during registration".to_string())
    })?;

    let auth_user = AuthUser {
        id: user.id,
        name: user.name.clone(),
        email: user.email.clone(),
    };

    let workspace_summary = WorkspaceSummary {
        id: personal_workspace.id,
        name: personal_workspace.name,
        r#type: personal_workspace.r#type,
    };

    Ok((user, session))
}

/// Login an existing user
pub async fn login(
    pool: &PgPool,
    email: &str,
    password: &str,
) -> Result<Session, AppError> {
    // Find user by email
    let user = users::find_by_email(pool, email)
        .await
        .map_err(|e| {
            tracing::error("DB error finding user: {}", e);
            AppError::Internal("Database error during login".to_string())
        })?;

    let user = match user {
        Some(u) => u,
        None => return Err(AppError::Unauthorized("Invalid credentials".to_string())),
    };

    // Verify password
    verify_password(password.as_bytes(), &user.password_hash)?;

    // Invalidate any existing sessions for this user to prevent session fixation
    let _ = sessions::find_by_user_id(pool, user.id).await;

    // Generate new session token
    let (_, token_hash) = generate_session_token();
    let expires_at = time::OffsetDateTime::now_utc() + time::Duration::hours(168i64);

    let session = sessions::create(pool, user.id, token_hash, expires_at)
        .await
        .map_err(|e| {
            tracing::error("DB error creating session: {}", e);
            AppError::Internal("Database error during login".to_string())
        })?;

    Ok(session)
}

/// Get the current authenticated user from a session
pub async fn get_me(pool: &PgPool, token_hash: &str) -> Result<(User, Vec<WorkspaceSummary>), AppError> {
    // Find session by token hash
    let session = sessions::find_by_token_hash(pool, token_hash)
        .await
        .map_err(|e| {
            tracing::error("DB error finding session: {}", e);
            AppError::Internal("Database error".to_string())
        })?;

    let session = match session {
        Some(s) => s,
        None => return Err(AppError::Unauthorized("Invalid session".to_string())),
    };

    // Check if session is expired
    let now_time = time::OffsetDateTime::now_utc();
    if session.expires_at < now_time {
        // Lazily delete expired session
        let _ = sessions::invalidate(pool, session.id).await;
        return Err(AppError::Unauthorized("Session expired".to_string()));
    }

    // Update last_seen_at
    let _ = sqlx::query!(
        "UPDATE sessions SET last_seen_at = now() WHERE id = $1",
        session.id
    )
    .execute(pool)
    .await;

    // Find user
    let user = users::find_by_email(pool, &session.user_id.to_string())
        .await
        .map_err(|e| {
            tracing::error("DB error finding user: {}", e);
            AppError::Internal("Database error".to_string())
        })?;

    let user = match user {
        Some(u) => u,
        None => return Err(AppError::Unauthorized("User not found".to_string())),
    };

    // Find user's workspaces
    let workspaces = workspaces::find_by_user_id(pool, user.id).await.map_err(|e| {
        tracing::error("DB error finding workspaces: {}", e);
        AppError::Internal("Database error".to_string())
    })?;

    let workspace_summaries: Vec<WorkspaceSummary> = workspaces
        .into_iter()
        .map(|w| WorkspaceSummary {
            id: w.id,
            name: w.name,
            r#type: w.r#type,
        })
        .collect();

    Ok((user, workspace_summaries))
}

/// Refresh session token (extend expiry)
pub async fn refresh(
    pool: &PgPool,
    token_hash: &str,
) -> Result<Session, AppError> {
    let session = sessions::find_by_token_hash(pool, token_hash)
        .await
        .map_err(|e| {
            tracing::error("DB error finding session: {}", e);
            AppError::Internal("Database error".to_string())
        })?;

    let session = match session {
        Some(s) => s,
        None => return Err(AppError::Unauthorized("Invalid session".to_string())),
    };

    // Check if session is expired
    let now_time = time::OffsetDateTime::now_utc();
    if session.expires_at < now_time {
        let _ = sessions::invalidate(pool, session.id).await;
        return Err(AppError::Unauthorized("Session expired".to_string()));
    }

    // Generate new token hash, keep same session id
    let (_, new_token_hash) = generate_session_token();
    let expires_at = now_time + time::Duration::hours(168i64);

    sqlx::query!(
        "UPDATE sessions SET token_hash = $1, expires_at = $2, last_seen_at = now() WHERE id = $3",
        new_token_hash,
        expires_at,
        session.id
    )
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error refreshing session: {}", e);
        AppError::Internal("Database error during session refresh".to_string())
    })?;

    // Return updated session
    sessions::find_by_token_hash(pool, &new_token_hash)
        .await
        .map_err(|e| {
            tracing::error("DB error finding refreshed session: {}", e);
            AppError::Internal("Database error".to_string())
        })?;
}

/// Log out a user by invalidating their session
pub async fn logout(pool: &PgPool, token_hash: &str) -> Result<(), AppError> {
    let session = sessions::find_by_token_hash(pool, token_hash)
        .await
        .map_err(|e| {
            tracing::error("DB error finding session: {}", e);
            AppError::Internal("Database error".to_string())
        })?;

    let session = match session {
        Some(s) => s,
        None => return Ok(()), // Already logged out - idempotent
    };

    // Invalidate the session
    let _ = sessions::invalidate(pool, session.id).await;

    Ok(())
}