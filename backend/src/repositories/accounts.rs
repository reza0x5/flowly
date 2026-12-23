use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{Account, AccountType},
};

/// Balances are always derived from the opening balance and transactions.
const SELECT_WITH_BALANCE: &str = "
    SELECT a.id, a.name, a.type, a.opening_balance, a.is_active,
           (a.opening_balance + COALESCE((
               SELECT sum(CASE WHEN t.type = 'income' OR t.to_account_id = a.id
                               THEN t.amount ELSE -t.amount END)
               FROM transactions t
               WHERE t.workspace_id = a.workspace_id
                 AND (t.account_id = a.id OR t.from_account_id = a.id OR t.to_account_id = a.id)
           ), 0))::bigint AS balance,
           a.created_at, a.updated_at
    FROM accounts a
    WHERE a.workspace_id = $1 AND ($2::uuid IS NULL OR a.id = $2)
    ORDER BY a.is_active DESC, lower(a.name), a.id";

pub async fn list(pool: &PgPool, workspace_id: Uuid) -> Result<Vec<Account>, AppError> {
    Ok(sqlx::query_as(SELECT_WITH_BALANCE)
        .bind(workspace_id)
        .bind(None::<Uuid>)
        .fetch_all(pool)
        .await?)
}

async fn find(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<Account, AppError> {
    sqlx::query_as(SELECT_WITH_BALANCE)
        .bind(workspace_id)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Account not found".to_string()))
}

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    name: &str,
    account_type: AccountType,
    opening_balance: i64,
) -> Result<Account, AppError> {
    let id = sqlx::query_scalar(
        "INSERT INTO accounts (workspace_id, name, type, opening_balance) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(account_type)
    .bind(opening_balance)
    .fetch_one(pool)
    .await?;
    find(pool, workspace_id, id).await
}

pub async fn update(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    name: Option<&str>,
    account_type: Option<AccountType>,
    opening_balance: Option<i64>,
    is_active: Option<bool>,
) -> Result<Account, AppError> {
    sqlx::query(
        "UPDATE accounts SET name = COALESCE($3, name), type = COALESCE($4, type),
             opening_balance = COALESCE($5, opening_balance),
             is_active = COALESCE($6, is_active), updated_at = now()
         WHERE workspace_id = $1 AND id = $2",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(name)
    .bind(account_type)
    .bind(opening_balance)
    .bind(is_active)
    .execute(pool)
    .await?;
    find(pool, workspace_id, id).await
}

/// True when the account is in the workspace and is active or listed in `keep`.
pub async fn is_selectable(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    keep: &[Uuid],
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE workspace_id = $1 AND id = $2 AND (is_active OR id = ANY($3)))",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(keep)
    .fetch_one(pool)
    .await?)
}
