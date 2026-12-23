use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use chrono::NaiveDate;
use serde::Deserialize;

use crate::{
    errors::AppError,
    extract::{ApiJson, Member, ResourceId},
    repositories::debts::{self, DebtInput},
    response::ApiResponse,
    services::{
        debts::{Debt, MAX_INSTALLMENTS, with_schedule},
        transactions::{MAX_AMOUNT, validate_date},
    },
    state::AppState,
    validation::{invalid, validate_name},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebtPayload {
    name: String,
    total: i64,
    monthly_amount: Option<i64>,
    first_due_date: Option<NaiveDate>,
}

impl DebtPayload {
    fn validate(&self) -> Result<DebtInput<'_>, AppError> {
        let name = validate_name(&self.name)?;
        if !(1..=MAX_AMOUNT).contains(&self.total) {
            return Err(invalid("total", "Total must be 1 to 1000000000000"));
        }
        if let Some(monthly) = self.monthly_amount {
            if !(1..=self.total).contains(&monthly) {
                return Err(invalid(
                    "monthly_amount",
                    "Monthly amount must be 1 to the total",
                ));
            }
            if (self.total - 1) / monthly >= MAX_INSTALLMENTS {
                return Err(invalid(
                    "monthly_amount",
                    "Monthly amount needs more than 1200 installments",
                ));
            }
            if self.first_due_date.is_none() {
                return Err(invalid(
                    "first_due_date",
                    "Installments need a first due date",
                ));
            }
        }
        Ok(DebtInput {
            name,
            total: self.total,
            monthly_amount: self.monthly_amount,
            first_due_date: self
                .first_due_date
                .map(|date| validate_date("first_due_date", date))
                .transpose()?,
        })
    }
}

pub async fn list(
    State(state): State<AppState>,
    member: Member,
) -> Result<ApiResponse<Vec<Debt>>, AppError> {
    let today = state.config.today();
    let rows = debts::list(&state.db, member.workspace_id).await?;
    let debts = rows.into_iter().map(|row| with_schedule(row, today));
    Ok(ApiResponse::ok(debts.collect()))
}

pub async fn create(
    State(state): State<AppState>,
    member: Member,
    ApiJson(payload): ApiJson<DebtPayload>,
) -> Result<impl IntoResponse, AppError> {
    let row = debts::create(&state.db, member.workspace_id, &payload.validate()?).await?;
    let debt = with_schedule(row, state.config.today());
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(debt))))
}

pub async fn replace(
    State(state): State<AppState>,
    member: Member,
    ResourceId(id): ResourceId,
    ApiJson(payload): ApiJson<DebtPayload>,
) -> Result<ApiResponse<Debt>, AppError> {
    let row = debts::replace(&state.db, member.workspace_id, id, &payload.validate()?).await?;
    Ok(ApiResponse::ok(with_schedule(row, state.config.today())))
}

pub async fn delete(
    State(state): State<AppState>,
    member: Member,
    ResourceId(id): ResourceId,
) -> Result<StatusCode, AppError> {
    debts::delete(&state.db, member.workspace_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
