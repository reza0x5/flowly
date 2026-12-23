use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::{errors::AppError, models::User};

pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<User>, AppError> {
    sqlx::query_as(
        "SELECT id, name, email, password_hash, created_at, updated_at FROM users WHERE email = $1",
    )
    .bind(email)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("finding user by email: {e}")))
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<User>, AppError> {
    sqlx::query_as(
        "SELECT id, name, email, password_hash, created_at, updated_at FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("finding user by id: {e}")))
}

pub async fn create(
    db: impl PgExecutor<'_>,
    name: &str,
    email: &str,
    password_hash: &str,
) -> Result<User, AppError> {
    sqlx::query_as(
        "INSERT INTO users (name, email, password_hash) VALUES ($1, $2, $3) RETURNING id, name, email, password_hash, created_at, updated_at",
    )
    .bind(name)
    .bind(email)
    .bind(password_hash)
    .fetch_one(db)
    .await
    .map_err(|e| {
        if e.as_database_error().and_then(|e| e.constraint()) == Some("users_email_unique") {
            return AppError::Conflict("Email already registered".to_string());
        }
        AppError::Internal(format!("creating user: {e}"))
    })
}

pub async fn any_exist(db: impl PgExecutor<'_>) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(db)
        .await?)
}

/// Makes concurrent first registrations wait for each other until commit.
pub async fn lock_registration(db: impl PgExecutor<'_>) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('flowly.registration'))")
        .execute(db)
        .await?;
    Ok(())
}

/// Replaces the password and signs the user out everywhere.
pub async fn set_password(
    pool: &PgPool,
    email: &str,
    password_hash: &str,
) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "UPDATE users SET password_hash = $2, updated_at = now() WHERE email = $1 RETURNING id",
    )
    .bind(email)
    .bind(password_hash)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(id) = id {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(id.is_some())
}
