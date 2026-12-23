use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::errors::AppError;

pub async fn create(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    token_hash: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at, last_seen_at) VALUES ($1, $2, $3, now())",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(expires_at)
    .execute(db)
    .await
    .map_err(|e| AppError::Internal(format!("creating session: {e}")))?;
    Ok(())
}

/// Marks an unexpired session as seen and returns its user id.
pub async fn touch_active(pool: &PgPool, token_hash: &str) -> Result<Option<Uuid>, AppError> {
    sqlx::query_scalar(
        "UPDATE sessions SET last_seen_at = now() WHERE token_hash = $1 AND expires_at > now() RETURNING user_id",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("finding session: {e}")))
}

pub async fn delete_by_token_hash(pool: &PgPool, token_hash: &str) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(token_hash)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(format!("deleting session: {e}")))?;
    Ok(())
}

pub async fn delete_expired_for_user(pool: &PgPool, user_id: Uuid) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND expires_at <= now()")
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(format!("deleting expired sessions: {e}")))?;
    Ok(())
}
