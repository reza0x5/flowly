use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{Transaction, TransactionType},
};

/// A validated transaction, shaped like the table row.
pub struct TransactionRow {
    pub r#type: TransactionType,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub debt_id: Option<Uuid>,
    pub from_account_id: Option<Uuid>,
    pub to_account_id: Option<Uuid>,
    pub amount: i64,
    pub description: Option<String>,
    pub transaction_date: NaiveDate,
}

#[derive(Default)]
pub struct TransactionFilter {
    pub r#type: Option<TransactionType>,
    pub account_id: Option<Uuid>,
    pub category_id: Option<Uuid>,
    pub debt_id: Option<Uuid>,
    pub start: Option<NaiveDate>,
    pub end: Option<NaiveDate>,
}

#[derive(sqlx::FromRow)]
pub struct ExportRow {
    pub transaction_date: NaiveDate,
    pub r#type: TransactionType,
    pub category: Option<String>,
    pub account: Option<String>,
    pub to_account: Option<String>,
    pub debt: Option<String>,
    pub amount: i64,
    pub description: Option<String>,
}

fn not_found() -> AppError {
    AppError::NotFound("Transaction not found".to_string())
}

pub async fn list(
    pool: &PgPool,
    workspace_id: Uuid,
    filter: &TransactionFilter,
    limit: i64,
    offset: i64,
) -> Result<Vec<Transaction>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, type, account_id, category_id, debt_id, from_account_id, to_account_id, amount, description, transaction_date, created_at, updated_at
         FROM transactions
         WHERE workspace_id = $1
           AND ($2::varchar IS NULL OR type = $2)
           AND ($3::uuid IS NULL OR account_id = $3 OR from_account_id = $3 OR to_account_id = $3)
           AND ($4::uuid IS NULL OR category_id = $4)
           AND ($5::date IS NULL OR transaction_date >= $5)
           AND ($6::date IS NULL OR transaction_date <= $6)
           AND ($9::uuid IS NULL OR debt_id = $9)
         ORDER BY transaction_date DESC, created_at DESC, id DESC
         LIMIT $7 OFFSET $8",
    )
    .bind(workspace_id)
    .bind(filter.r#type)
    .bind(filter.account_id)
    .bind(filter.category_id)
    .bind(filter.start)
    .bind(filter.end)
    .bind(limit)
    .bind(offset)
    .bind(filter.debt_id)
    .fetch_all(pool)
    .await?)
}

pub async fn find(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<Transaction, AppError> {
    sqlx::query_as(
        "SELECT id, type, account_id, category_id, debt_id, from_account_id, to_account_id, amount, description, transaction_date, created_at, updated_at
         FROM transactions WHERE workspace_id = $1 AND id = $2",
    )
    .bind(workspace_id)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(not_found)
}

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    user_id: Uuid,
    row: &TransactionRow,
) -> Result<Transaction, AppError> {
    Ok(sqlx::query_as(
        "INSERT INTO transactions (workspace_id, created_by, type, account_id, category_id, from_account_id, to_account_id, amount, description, transaction_date, debt_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         RETURNING id, type, account_id, category_id, debt_id, from_account_id, to_account_id, amount, description, transaction_date, created_at, updated_at",
    )
    .bind(workspace_id)
    .bind(user_id)
    .bind(row.r#type)
    .bind(row.account_id)
    .bind(row.category_id)
    .bind(row.from_account_id)
    .bind(row.to_account_id)
    .bind(row.amount)
    .bind(&row.description)
    .bind(row.transaction_date)
    .bind(row.debt_id)
    .fetch_one(pool)
    .await?)
}

pub async fn replace(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    row: &TransactionRow,
) -> Result<Transaction, AppError> {
    sqlx::query_as(
        "UPDATE transactions SET type = $3, account_id = $4, category_id = $5, from_account_id = $6, to_account_id = $7,
             amount = $8, description = $9, transaction_date = $10, debt_id = $11, updated_at = now()
         WHERE workspace_id = $1 AND id = $2
         RETURNING id, type, account_id, category_id, debt_id, from_account_id, to_account_id, amount, description, transaction_date, created_at, updated_at",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(row.r#type)
    .bind(row.account_id)
    .bind(row.category_id)
    .bind(row.from_account_id)
    .bind(row.to_account_id)
    .bind(row.amount)
    .bind(&row.description)
    .bind(row.transaction_date)
    .bind(row.debt_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(not_found)
}

pub async fn delete(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM transactions WHERE workspace_id = $1 AND id = $2")
        .bind(workspace_id)
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(())
}

/// Every transaction with names instead of ids, oldest first.
pub async fn export(pool: &PgPool, workspace_id: Uuid) -> Result<Vec<ExportRow>, AppError> {
    Ok(sqlx::query_as(
        "SELECT t.transaction_date, t.type, c.name AS category,
                COALESCE(a.name, f.name) AS account, o.name AS to_account,
                d.name AS debt, t.amount, t.description
         FROM transactions t
         LEFT JOIN categories c ON c.id = t.category_id
         LEFT JOIN accounts a ON a.id = t.account_id
         LEFT JOIN accounts f ON f.id = t.from_account_id
         LEFT JOIN accounts o ON o.id = t.to_account_id
         LEFT JOIN debts d ON d.id = t.debt_id
         WHERE t.workspace_id = $1
         ORDER BY t.transaction_date, t.created_at, t.id",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await?)
}
