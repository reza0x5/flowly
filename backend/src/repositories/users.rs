use uuid::Uuid;
use sqlx::PgPool;

use crate::{errors::AppError, models::User};

pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<User>, AppError> {
    let user = sqlx::query_as!(
        User,
        "SELECT id, name, email, password_hash, created_at, updated_at FROM users WHERE email = $1",
        email
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error finding user by email: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(user)
}

pub async fn create(
    pool: &PgPool,
    name: &str,
    email: &str,
    password_hash: String,
) -> Result<User, AppError> {
    let user = sqlx::query_as!(
        User,
        "INSERT INTO users (name, email, password_hash) VALUES ($1, $2, $3) RETURNING id, name, email, password_hash, created_at, updated_at",
        name,
        email,
        password_hash
    )
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("users_email_unique") {
            return AppError::Conflict(format!("Email already registered: {}", email));
        }
        tracing::error!("DB error creating user: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(user)
}