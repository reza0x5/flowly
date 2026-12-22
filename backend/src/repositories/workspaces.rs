use uuid::Uuid;
use sqlx::PgPool;
use crate::{errors::AppError, models::{Workspace, WorkspaceType, WorkspaceMember, WorkspaceRole}};

pub async fn create(
    pool: &PgPool,
    name: &str,
    r#type: WorkspaceType,
) -> Result<Workspace, AppError> {
    let workspace = sqlx::query_as!(
        Workspace,
        "INSERT INTO workspaces (name, type, currency) VALUES ($1, $2, 'IDR') RETURNING id, name, type as \"type: WorkspaceType\", currency, created_at, updated_at",
        name,
        r#type as WorkspaceType
    )
    .fetch_one(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error creating workspace: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(workspace)
}

pub async fn create_with_owner(
    pool: &PgPool,
    name: &str,
    r#type: WorkspaceType,
    user_id: Uuid,
) -> Result<Workspace, AppError> {
    let mut tx = pool.begin().await.map_err(|e| {
        tracing::error("DB error starting transaction: {}", e);
        AppError::Internal(e.to_string())
    })?;

    let workspace = sqlx::query_as!(
        Workspace,
        "INSERT INTO workspaces (name, type, currency) VALUES ($1, $2, 'IDR') RETURNING id, name, type as \"type: WorkspaceType\", currency, created_at, updated_at",
        name,
        r#type as WorkspaceType
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error("DB error creating workspace: {}", e);
        AppError::Internal(e.to_string())
    })?;

    sqlx::query!(
        "INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, $3)",
        workspace.id,
        user_id,
        WorkspaceRole::Owner as WorkspaceRole
    )
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        tracing::error("DB error creating workspace member: {}", e);
        AppError::Internal(e.to_string())
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error("DB error committing transaction: {}", e);
        AppError::Internal(e.to_string())
    })?;

    Ok(workspace)
}

pub async fn find_by_user_id(pool: &PgPool, user_id: Uuid) -> Result<Vec<Workspace>, AppError> {
    let workspaces = sqlx::query_as!(
        Workspace,
        "SELECT w.id, w.name, w.type as \"type: WorkspaceType\", w.currency, w.created_at, w.updated_at
         FROM workspaces w
         JOIN workspace_members wm ON wm.workspace_id = w.id
         WHERE wm.user_id = $1
         ORDER BY w.created_at",
        user_id
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error finding workspaces by user: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(workspaces)
}

pub async fn find_by_id(pool: &PgPool, workspace_id: Uuid) -> Result<Option<Workspace>, AppError> {
    let workspace = sqlx::query_as!(
        Workspace,
        "SELECT id, name, type as \"type: WorkspaceType\", currency, created_at, updated_at FROM workspaces WHERE id = $1",
        workspace_id
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error finding workspace by id: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(workspace)
}

pub async fn create_default_categories(pool: &PgPool, workspace_id: Uuid) -> Result<(), AppError> {
    let income_categories = [
        "Salary",
        "Freelance",
        "Investments",
        "Gifts",
        "Other Income",
    ];
    let expense_categories = [
        "Housing",
        "Food",
        "Transportation",
        "Utilities",
        "Healthcare",
        "Entertainment",
        "Shopping",
        "Education",
        "Personal Care",
        "Other Expenses",
    ];

    for name in income_categories {
        sqlx::query!(
            "INSERT INTO categories (workspace_id, name, type) VALUES ($1, $2, 'income')",
            workspace_id,
            name
        )
        .execute(pool)
        .await
        .map_err(|e| {
            tracing::error("DB error creating income category: {}", e);
            AppError::Internal(e.to_string())
        })?;
    }

    for name in expense_categories {
        sqlx::query!(
            "INSERT INTO categories (workspace_id, name, type) VALUES ($1, $2, 'expense')",
            workspace_id,
            name
        )
        .execute(pool)
        .await
        .map_err(|e| {
            tracing::error("DB error creating expense category: {}", e);
            AppError::Internal(e.to_string())
        })?;
    }

    Ok(())
}

pub async fn find_categories(
    pool: &PgPool,
    workspace_id: Uuid,
    category_type: &str,
) -> Result<Vec<crate::models::Category>, AppError> {
    let categories = sqlx::query_as!(
        crate::models::Category,
        "SELECT id, workspace_id, name, type, is_active, created_at, updated_at FROM categories WHERE workspace_id = $1 AND type = $2 AND is_active = true ORDER BY name",
        workspace_id,
        category_type
    )
    .fetch_all(pool)
    .await
    .map_err(|e| {
        tracing::error("DB error finding categories: {}", e);
        AppError::Internal(e.to_string())
    })?;
    Ok(categories)
}