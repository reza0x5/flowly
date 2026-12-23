use axum::extract::State;
use serde::Deserialize;

use crate::{
    errors::AppError,
    extract::{ApiJson, Member},
    models::WorkspaceSummary,
    repositories::workspaces,
    response::ApiResponse,
    state::AppState,
    validation::validate_name,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameWorkspace {
    name: String,
}

pub async fn rename(
    State(state): State<AppState>,
    member: Member,
    ApiJson(payload): ApiJson<RenameWorkspace>,
) -> Result<ApiResponse<WorkspaceSummary>, AppError> {
    let name = validate_name(&payload.name)?;
    let workspace = workspaces::rename(&state.db, member.workspace_id, name).await?;
    Ok(ApiResponse::ok(workspace.into()))
}
