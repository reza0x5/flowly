//! Extractors that keep every rejection inside the JSON error envelope.

use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Path, Query, Request},
    http::{HeaderMap, header, request::Parts},
};
use serde::{Deserialize, de::DeserializeOwned};
use uuid::Uuid;

use crate::{
    config::Config, errors::AppError, models::User, repositories::workspaces, services::auth,
    state::AppState,
};

pub struct ApiJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ApiJson<T> {
    type Rejection = AppError;

    async fn from_request(request: Request, state: &S) -> Result<Self, AppError> {
        let Json(value) = Json::from_request(request, state)
            .await
            .map_err(|e| AppError::BadRequest(e.body_text()))?;
        Ok(Self(value))
    }
}

pub struct ApiQuery<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for ApiQuery<T> {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, AppError> {
        let Query(value) = Query::from_request_parts(parts, state)
            .await
            .map_err(|e| AppError::BadRequest(e.body_text()))?;
        Ok(Self(value))
    }
}

/// The `{id}` path segment.
pub struct ResourceId(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for ResourceId {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, AppError> {
        #[derive(Deserialize)]
        struct Params {
            id: Uuid,
        }
        let Path(params) = Path::<Params>::from_request_parts(parts, state)
            .await
            .map_err(|_| AppError::NotFound("Resource not found".to_string()))?;
        Ok(Self(params.id))
    }
}

pub fn session_token<'a>(headers: &'a HeaderMap, config: &Config) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == config.session_cookie_name)
        .map(|(_, token)| token)
}

pub struct CurrentUser(pub User);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let token = session_token(&parts.headers, &state.config)
            .ok_or_else(|| AppError::Unauthorized("Missing session cookie".to_string()))?;
        Ok(Self(auth::authenticate(&state.db, token).await?))
    }
}

/// Proof that the current user belongs to the `{workspace_id}` in the path.
/// Every workspace-scoped handler must take this and query by its id.
pub struct Member {
    pub workspace_id: Uuid,
    pub user_id: Uuid,
}

impl FromRequestParts<AppState> for Member {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        #[derive(Deserialize)]
        struct Params {
            workspace_id: Uuid,
        }
        let not_found = || AppError::NotFound("Workspace not found".to_string());

        let CurrentUser(user) = CurrentUser::from_request_parts(parts, state).await?;
        let Path(params) = Path::<Params>::from_request_parts(parts, state)
            .await
            .map_err(|_| not_found())?;
        if !workspaces::is_member(&state.db, params.workspace_id, user.id).await? {
            return Err(not_found());
        }
        Ok(Self {
            workspace_id: params.workspace_id,
            user_id: user.id,
        })
    }
}
