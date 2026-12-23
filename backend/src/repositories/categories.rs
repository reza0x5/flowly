use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{Category, CategoryType},
};

fn map_write_error(e: sqlx::Error) -> AppError {
    match e.as_database_error().and_then(|e| e.constraint()) {
        Some("categories_active_name_unique_idx") => {
            AppError::Conflict("Category name already exists".to_string())
        }
        _ => e.into(),
    }
}

pub async fn list(pool: &PgPool, workspace_id: Uuid) -> Result<Vec<Category>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, name, type, is_active, created_at, updated_at FROM categories WHERE workspace_id = $1 ORDER BY is_active DESC, type, lower(name), id",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await?)
}

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    name: &str,
    category_type: CategoryType,
) -> Result<Category, AppError> {
    sqlx::query_as(
        "INSERT INTO categories (workspace_id, name, type) VALUES ($1, $2, $3) RETURNING id, name, type, is_active, created_at, updated_at",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(category_type)
    .fetch_one(pool)
    .await
    .map_err(map_write_error)
}

pub async fn update(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    name: Option<&str>,
    is_active: Option<bool>,
) -> Result<Category, AppError> {
    sqlx::query_as(
        "UPDATE categories SET name = COALESCE($3, name), is_active = COALESCE($4, is_active), updated_at = now()
         WHERE workspace_id = $1 AND id = $2 RETURNING id, name, type, is_active, created_at, updated_at",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(name)
    .bind(is_active)
    .fetch_optional(pool)
    .await
    .map_err(map_write_error)?
    .ok_or_else(|| AppError::NotFound("Category not found".to_string()))
}

/// True when the category is in the workspace, has the right type, and is
/// active or equal to `keep`.
pub async fn is_selectable(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    category_type: CategoryType,
    keep: Option<Uuid>,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM categories WHERE workspace_id = $1 AND id = $2 AND type = $3 AND (is_active OR id = $4))",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(category_type)
    .bind(keep)
    .fetch_one(pool)
    .await?)
}
