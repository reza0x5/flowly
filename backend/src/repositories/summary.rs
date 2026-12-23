use chrono::NaiveDate;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{errors::AppError, models::CategoryType};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupBy {
    Day,
    Month,
}

impl GroupBy {
    fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Month => "month",
        }
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Bucket {
    /// First day of the bucket.
    pub date: NaiveDate,
    pub income: i64,
    pub expense: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct CategoryTotal {
    pub category_id: Uuid,
    pub name: String,
    pub r#type: CategoryType,
    pub total: i64,
}

/// One bucket per day or month in the inclusive range, including empty ones.
pub async fn cash_flow(
    pool: &PgPool,
    workspace_id: Uuid,
    start: NaiveDate,
    end: NaiveDate,
    group_by: GroupBy,
) -> Result<Vec<Bucket>, AppError> {
    Ok(sqlx::query_as(
        "SELECT b::date AS date,
                COALESCE(sum(t.amount) FILTER (WHERE t.type = 'income'), 0)::bigint AS income,
                COALESCE(sum(t.amount) FILTER (WHERE t.type = 'expense'), 0)::bigint AS expense
         FROM generate_series(
                  date_trunc($4::text, $2::date::timestamp),
                  $3::date::timestamp,
                  ('1 ' || $4::text)::interval
              ) AS b
         LEFT JOIN transactions t
             ON t.workspace_id = $1
            AND t.transaction_date BETWEEN $2 AND $3
            AND date_trunc($4::text, t.transaction_date::timestamp) = b
         GROUP BY b
         ORDER BY b",
    )
    .bind(workspace_id)
    .bind(start)
    .bind(end)
    .bind(group_by.as_str())
    .fetch_all(pool)
    .await?)
}

pub async fn by_category(
    pool: &PgPool,
    workspace_id: Uuid,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<CategoryTotal>, AppError> {
    Ok(sqlx::query_as(
        "SELECT c.id AS category_id, c.name, c.type, sum(t.amount)::bigint AS total
         FROM transactions t
         JOIN categories c ON c.id = t.category_id
         WHERE t.workspace_id = $1 AND t.transaction_date BETWEEN $2 AND $3
         GROUP BY c.id
         ORDER BY total DESC, c.name, c.id",
    )
    .bind(workspace_id)
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await?)
}
