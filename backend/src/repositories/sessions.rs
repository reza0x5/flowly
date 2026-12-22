use uuid::Uuid;
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::{errors::AppError, models::Session};

pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    token_hash: String,
    expires_at: time::OffsetDateTime,
) -> Result<Session, AppError> {
    let session = sqlx::query_as!(
        Session,
        "INSERT INTO sessions (user_id, token_hash, expires_at, created_at, last_seen_at) VALUES ($1, $2, $3, now(), now()) RETURNING id, user_id, token_hash, expires_at, created_at, last_seen_at",
        user_id,
        token_hash,
        expires_at
    )
    .fetch_one(pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error creating session: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(session)
}

pub async fn find_by_token_hash(pool: &PgPool, token_hash: &str) -> Result<Option<Session>, AppError> {
    let session = sqlx::query_as!(
        Session,
        "SELECT id, user_id, token_hash, expires_at, created_at, last_seen_at FROM sessions WHERE token_hash = $1",
        token_hash
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error finding session by token hash: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(session)
}

pub async fn find_by_user_id(pool: &PgPool, user_id: Uuid) -> Result<Vec<Session>, AppError> {
    let sessions = sqlx::query_as!(
        Session,
        "SELECT id, user_id, token_hash, expires_at, created_at, last_seen_at FROM sessions WHERE user_id = $1 ORDER BY expires_at DESC",
        user_id
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error finding sessions by user id: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(sessions)
}

pub async fn invalidate(pool: &PgPool, session_id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        "DELETE FROM sessions WHERE id = $1",
        session_id
    )
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error invalidating session: {}", e);
        AppError::Internal(e.to_string())
    })?;
    if result.rows_affected() == 0 {
        return Err(AppError::Unauthorized("Session not found".to_string()));
    }
    Ok(())
}

pub async fn cleanup_expired(pool: &PgPool) -> Result<usize, AppError> {
    let result = sqlx::query!(
        "DELETE FROM sessions WHERE expires_at < now()"
    )
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error cleaning expired sessions: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(result.rows_affected() as usize)
}