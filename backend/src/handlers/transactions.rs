use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    errors::AppError,
    extract::{ApiJson, ApiQuery, Member, ResourceId},
    models::{Transaction, TransactionType},
    repositories::transactions::{self, TransactionFilter},
    response::ApiResponse,
    services::transactions::{self as service, TransactionInput, validate_date},
    state::AppState,
    validation::invalid,
};

const DEFAULT_LIMIT: i64 = 20;
const MAX_LIMIT: i64 = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListQuery {
    r#type: Option<TransactionType>,
    account_id: Option<Uuid>,
    category_id: Option<Uuid>,
    debt_id: Option<Uuid>,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    page: Option<u32>,
    limit: Option<i64>,
}

#[derive(Serialize)]
pub struct TransactionPage {
    items: Vec<Transaction>,
    page: u32,
    limit: i64,
    has_more: bool,
}

pub async fn list(
    State(state): State<AppState>,
    member: Member,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<ApiResponse<TransactionPage>, AppError> {
    let page = query.page.unwrap_or(1);
    if page == 0 {
        return Err(invalid("page", "Page starts at 1"));
    }
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(invalid("limit", "Limit must be 1 to 100"));
    }
    let filter = TransactionFilter {
        r#type: query.r#type,
        account_id: query.account_id,
        category_id: query.category_id,
        debt_id: query.debt_id,
        start: query.start.map(|d| validate_date("start", d)).transpose()?,
        end: query.end.map(|d| validate_date("end", d)).transpose()?,
    };
    if let (Some(start), Some(end)) = (filter.start, filter.end)
        && start > end
    {
        return Err(invalid("end", "End date must not be before start date"));
    }

    // One extra row tells whether another page exists without a count query.
    let offset = i64::from(page - 1) * limit;
    let mut items =
        transactions::list(&state.db, member.workspace_id, &filter, limit + 1, offset).await?;
    let has_more = items.len() as i64 > limit;
    items.truncate(limit as usize);

    Ok(ApiResponse::ok(TransactionPage {
        items,
        page,
        limit,
        has_more,
    }))
}

pub async fn create(
    State(state): State<AppState>,
    member: Member,
    ApiJson(input): ApiJson<TransactionInput>,
) -> Result<impl IntoResponse, AppError> {
    let transaction =
        service::create(&state.db, member.workspace_id, member.user_id, input).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(transaction))))
}

pub async fn replace(
    State(state): State<AppState>,
    member: Member,
    ResourceId(id): ResourceId,
    ApiJson(input): ApiJson<TransactionInput>,
) -> Result<ApiResponse<Transaction>, AppError> {
    let transaction = service::replace(&state.db, member.workspace_id, id, input).await?;
    Ok(ApiResponse::ok(transaction))
}

pub async fn delete(
    State(state): State<AppState>,
    member: Member,
    ResourceId(id): ResourceId,
) -> Result<StatusCode, AppError> {
    transactions::delete(&state.db, member.workspace_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
