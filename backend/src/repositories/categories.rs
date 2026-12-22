use uuid::Uuid;
use sqlx::PgPool;
use crate::{errors::AppError, models::Category};

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    name: &str,
    category_type: &str,
) -> Result<Category, AppError> {
    let category = sqlx::query_as!(
        Category,
        "INSERT INTO categories (workspace_id, name, type) VALUES ($1, $2, $3) RETURNING id, workspace_id, name, type, is_active, created_at, updated_at",
        workspace_id,
        name,
        category_type
    )
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if e.to_string().contains("categories_active_name_unique_idx") {
            return AppError::Conflict(format!("Category name already exists: {}", name));
        }
        tracing::error("DB error creating category: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(category)
}

pub async fn find_active(
    pool: &PgPool,
    workspace_id: Uuid,
    category_type: &str,
) -> Result<Vec<Category>, AppError> {
    let categories = sqlx::query_as!(
        Category,
        "SELECT id, workspace_id, name, type, is_active, created_at, updated_at FROM categories WHERE workspace_id = $1 AND type = $2 AND is_active = true ORDER BY name",
        workspace_id,
        category_type
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error finding active categories: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(categories)
}

pub async fn deactivate(
    pool: &PgPool,
    category_id: Uuid,
) -> Result<(), AppError> {
    let result = sqlx::query!(
        "UPDATE categories SET is_active = false WHERE id = $1",
        category_id
    )
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error deactivating category: {}", e);
        AppError::Internal(e.to_string())
    })?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Category not found".to_string()));
    }
    Ok(())
}