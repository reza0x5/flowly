use sqlx::PgPool;
use uuid::Uuid;

use crate::{errors::AppError, models::Category};

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    name: &str,
    category_type: &str,
) -> Result<Category, AppError> {
    sqlx::query_as(
        "INSERT INTO categories (workspace_id, name, type) VALUES ($1, $2, $3) RETURNING id, workspace_id, name, type, is_active, created_at, updated_at",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(category_type)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if e.as_database_error().and_then(|e| e.constraint())
            == Some("categories_active_name_unique_idx")
        {
            return AppError::Conflict(format!("Category name already exists: {name}"));
        }
        AppError::Internal(format!("creating category: {e}"))
    })
}

pub async fn find_active(
    pool: &PgPool,
    workspace_id: Uuid,
    category_type: &str,
) -> Result<Vec<Category>, AppError> {
    sqlx::query_as(
        "SELECT id, workspace_id, name, type, is_active, created_at, updated_at FROM categories WHERE workspace_id = $1 AND type = $2 AND is_active ORDER BY name",
    )
    .bind(workspace_id)
    .bind(category_type)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("finding active categories: {e}")))
}

pub async fn deactivate(
    pool: &PgPool,
    workspace_id: Uuid,
    category_id: Uuid,
) -> Result<(), AppError> {
    let result = sqlx::query(
        "UPDATE categories SET is_active = false, updated_at = now() WHERE id = $1 AND workspace_id = $2",
    )
    .bind(category_id)
    .bind(workspace_id)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("deactivating category: {e}")))?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Category not found".to_string()));
    }
    Ok(())
}
