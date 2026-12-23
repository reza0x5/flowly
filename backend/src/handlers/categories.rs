use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::Deserialize;

use crate::{
    errors::AppError,
    extract::{ApiJson, Member, ResourceId},
    models::{Category, CategoryType},
    repositories::categories,
    response::ApiResponse,
    state::AppState,
    validation::validate_name,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateCategory {
    name: String,
    r#type: CategoryType,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateCategory {
    name: Option<String>,
    is_active: Option<bool>,
}

pub async fn list(
    State(state): State<AppState>,
    member: Member,
) -> Result<ApiResponse<Vec<Category>>, AppError> {
    let categories = categories::list(&state.db, member.workspace_id).await?;
    Ok(ApiResponse::ok(categories))
}

pub async fn create(
    State(state): State<AppState>,
    member: Member,
    ApiJson(payload): ApiJson<CreateCategory>,
) -> Result<impl IntoResponse, AppError> {
    let name = validate_name(&payload.name)?;
    let category = categories::create(&state.db, member.workspace_id, name, payload.r#type).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(category))))
}

pub async fn update(
    State(state): State<AppState>,
    member: Member,
    ResourceId(id): ResourceId,
    ApiJson(payload): ApiJson<UpdateCategory>,
) -> Result<ApiResponse<Category>, AppError> {
    let name = payload.name.as_deref().map(validate_name).transpose()?;
    let category =
        categories::update(&state.db, member.workspace_id, id, name, payload.is_active).await?;
    Ok(ApiResponse::ok(category))
}
