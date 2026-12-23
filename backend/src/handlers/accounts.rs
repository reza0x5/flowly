use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::Deserialize;

use crate::{
    errors::AppError,
    extract::{ApiJson, Member, ResourceId},
    models::{Account, AccountType},
    repositories::accounts,
    response::ApiResponse,
    services::transactions::MAX_AMOUNT,
    state::AppState,
    validation::{invalid, validate_name},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateAccount {
    name: String,
    r#type: AccountType,
    #[serde(default)]
    opening_balance: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateAccount {
    name: Option<String>,
    r#type: Option<AccountType>,
    opening_balance: Option<i64>,
    is_active: Option<bool>,
}

fn validate_opening_balance(value: i64) -> Result<i64, AppError> {
    if !(0..=MAX_AMOUNT).contains(&value) {
        return Err(invalid(
            "opening_balance",
            "Opening balance must be 0 to 1000000000000",
        ));
    }
    Ok(value)
}

pub async fn list(
    State(state): State<AppState>,
    member: Member,
) -> Result<ApiResponse<Vec<Account>>, AppError> {
    let accounts = accounts::list(&state.db, member.workspace_id).await?;
    Ok(ApiResponse::ok(accounts))
}

pub async fn create(
    State(state): State<AppState>,
    member: Member,
    ApiJson(payload): ApiJson<CreateAccount>,
) -> Result<impl IntoResponse, AppError> {
    let account = accounts::create(
        &state.db,
        member.workspace_id,
        validate_name(&payload.name)?,
        payload.r#type,
        validate_opening_balance(payload.opening_balance)?,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(account))))
}

pub async fn update(
    State(state): State<AppState>,
    member: Member,
    ResourceId(id): ResourceId,
    ApiJson(payload): ApiJson<UpdateAccount>,
) -> Result<ApiResponse<Account>, AppError> {
    let account = accounts::update(
        &state.db,
        member.workspace_id,
        id,
        payload.name.as_deref().map(validate_name).transpose()?,
        payload.r#type,
        payload
            .opening_balance
            .map(validate_opening_balance)
            .transpose()?,
        payload.is_active,
    )
    .await?;
    Ok(ApiResponse::ok(account))
}
