use axum::extract::State;
use serde::Serialize;

use crate::{errors::AppError, response::ApiResponse, state::AppState};

#[derive(Debug, Serialize)]
pub struct HealthData {
    pub status: &'static str,
    pub database: &'static str,
}

pub async fn health(State(state): State<AppState>) -> Result<ApiResponse<HealthData>, AppError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "database health check failed");
            AppError::ServiceUnavailable("Database is unavailable".to_string())
        })?;

    Ok(ApiResponse::ok(HealthData {
        status: "ok",
        database: "ok",
    }))
}
