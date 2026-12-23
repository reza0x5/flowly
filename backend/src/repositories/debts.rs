use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::errors::AppError;

#[derive(sqlx::FromRow)]
pub struct DebtRow {
    pub id: Uuid,
    pub name: String,
    pub total: i64,
    pub monthly_amount: Option<i64>,
    pub first_due_date: Option<NaiveDate>,
    pub paid: i64,
}

pub struct DebtInput<'a> {
    pub name: &'a str,
    pub total: i64,
    pub monthly_amount: Option<i64>,
    pub first_due_date: Option<NaiveDate>,
}

const SELECT_WITH_PAID: &str = "
    SELECT d.id, d.name, d.total, d.monthly_amount, d.first_due_date,
           COALESCE((
               SELECT sum(t.amount) FROM transactions t
               WHERE t.workspace_id = d.workspace_id AND t.debt_id = d.id
           ), 0)::bigint AS paid
    FROM debts d
    WHERE d.workspace_id = $1 AND ($2::uuid IS NULL OR d.id = $2)
    ORDER BY lower(d.name), d.id";

fn not_found() -> AppError {
    AppError::NotFound("Debt not found".to_string())
}

pub async fn list(pool: &PgPool, workspace_id: Uuid) -> Result<Vec<DebtRow>, AppError> {
    Ok(sqlx::query_as(SELECT_WITH_PAID)
        .bind(workspace_id)
        .bind(None::<Uuid>)
        .fetch_all(pool)
        .await?)
}

async fn find(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<DebtRow, AppError> {
    sqlx::query_as(SELECT_WITH_PAID)
        .bind(workspace_id)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(not_found)
}

pub async fn create(
    pool: &PgPool,
    workspace_id: Uuid,
    input: &DebtInput<'_>,
) -> Result<DebtRow, AppError> {
    let id = sqlx::query_scalar(
        "INSERT INTO debts (workspace_id, name, total, monthly_amount, first_due_date) VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(workspace_id)
    .bind(input.name)
    .bind(input.total)
    .bind(input.monthly_amount)
    .bind(input.first_due_date)
    .fetch_one(pool)
    .await?;
    find(pool, workspace_id, id).await
}

pub async fn replace(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
    input: &DebtInput<'_>,
) -> Result<DebtRow, AppError> {
    sqlx::query(
        "UPDATE debts SET name = $3, total = $4, monthly_amount = $5, first_due_date = $6, updated_at = now()
         WHERE workspace_id = $1 AND id = $2",
    )
    .bind(workspace_id)
    .bind(id)
    .bind(input.name)
    .bind(input.total)
    .bind(input.monthly_amount)
    .bind(input.first_due_date)
    .execute(pool)
    .await?;
    find(pool, workspace_id, id).await
}

pub async fn delete(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query("DELETE FROM debts WHERE workspace_id = $1 AND id = $2")
        .bind(workspace_id)
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(not_found());
    }
    Ok(())
}

pub async fn exists(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM debts WHERE workspace_id = $1 AND id = $2)",
    )
    .bind(workspace_id)
    .bind(id)
    .fetch_one(pool)
    .await?)
}
