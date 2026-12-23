use axum::extract::State;
use chrono::{Datelike, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    errors::AppError,
    extract::{ApiQuery, Member},
    models::CategoryType,
    repositories::{
        accounts,
        summary::{self, Bucket, CategoryTotal, GroupBy},
    },
    response::ApiResponse,
    services::transactions::validate_date,
    state::AppState,
    validation::invalid,
};

const MAX_DAILY_RANGE: i64 = 62;
const MAX_RANGE: i64 = 3660;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SummaryQuery {
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
}

#[derive(Serialize)]
pub struct Period {
    start: NaiveDate,
    end: NaiveDate,
}

#[derive(Serialize)]
pub struct Summary {
    period: Period,
    /// Current balance across all accounts, archived ones included.
    total_balance: i64,
    total_income: i64,
    total_expense: i64,
    net_cash_flow: i64,
    group_by: GroupBy,
    series: Vec<Bucket>,
    income_by_category: Vec<CategoryTotal>,
    expense_by_category: Vec<CategoryTotal>,
}

/// First and last day of the month containing `day`.
fn month_of(day: NaiveDate) -> (NaiveDate, NaiveDate) {
    let first = day - Days::new(u64::from(day.day0()));
    (first, first + Months::new(1) - Days::new(1))
}

/// Defaults to the current calendar month in `APP_TIMEZONE`.
pub async fn show(
    State(state): State<AppState>,
    member: Member,
    ApiQuery(query): ApiQuery<SummaryQuery>,
) -> Result<ApiResponse<Summary>, AppError> {
    let today = Utc::now()
        .with_timezone(&state.config.app_timezone)
        .date_naive();
    let (first, last) = month_of(today);
    let start = validate_date("start", query.start.unwrap_or(first))?;
    let end = validate_date("end", query.end.unwrap_or(last))?;
    let days = (end - start).num_days() + 1;
    if days < 1 {
        return Err(invalid("end", "End date must not be before start date"));
    }
    if days > MAX_RANGE {
        return Err(invalid("end", "Date range must be at most 3660 days"));
    }
    let group_by = if days <= MAX_DAILY_RANGE {
        GroupBy::Day
    } else {
        GroupBy::Month
    };

    let id = member.workspace_id;
    let accounts = accounts::list(&state.db, id).await?;
    let series = summary::cash_flow(&state.db, id, start, end, group_by).await?;
    let (income_by_category, expense_by_category) = summary::by_category(&state.db, id, start, end)
        .await?
        .into_iter()
        .partition(|c| c.r#type == CategoryType::Income);

    let total_income: i64 = series.iter().map(|b| b.income).sum();
    let total_expense: i64 = series.iter().map(|b| b.expense).sum();

    Ok(ApiResponse::ok(Summary {
        period: Period { start, end },
        total_balance: accounts.iter().map(|a| a.balance).sum(),
        total_income,
        total_expense,
        net_cash_flow: total_income - total_expense,
        group_by,
        series,
        income_by_category,
        expense_by_category,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_boundaries() {
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert_eq!(
            month_of(day(2028, 2, 29)),
            (day(2028, 2, 1), day(2028, 2, 29))
        );
        assert_eq!(
            month_of(day(2026, 12, 31)),
            (day(2026, 12, 1), day(2026, 12, 31))
        );
    }
}
