use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};

use crate::{
    config::Config,
    errors::AppError,
    extract::{ApiJson, CurrentUser, session_token},
    models::{AuthUser, User, Workspace, WorkspaceSummary},
    repositories::{users, workspaces},
    response::ApiResponse,
    services::auth,
    state::AppState,
};

#[derive(Deserialize)]
pub struct RegisterPayload {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct LoginPayload {
    pub email: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginData {
    pub user: AuthUser,
}

#[derive(Serialize)]
pub struct AccountData {
    pub user: AuthUser,
    pub workspaces: Vec<WorkspaceSummary>,
}

impl From<User> for AuthUser {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            name: user.name,
            email: user.email,
        }
    }
}

impl From<Workspace> for WorkspaceSummary {
    fn from(workspace: Workspace) -> Self {
        Self {
            id: workspace.id,
            name: workspace.name,
            r#type: workspace.r#type,
        }
    }
}

impl AccountData {
    fn new(user: User, workspaces: Vec<Workspace>) -> Self {
        Self {
            user: user.into(),
            workspaces: workspaces.into_iter().map(Into::into).collect(),
        }
    }
}

fn session_cookie(config: &Config, token: &str, max_age_seconds: i64) -> String {
    format!(
        "{}={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age={max_age_seconds}{}",
        config.session_cookie_name,
        if config.session_cookie_secure {
            "; Secure"
        } else {
            ""
        }
    )
}

fn login_cookie(config: &Config, token: &str) -> String {
    session_cookie(config, token, config.session_ttl_hours * 3600)
}

#[derive(Serialize)]
pub struct RegistrationData {
    pub open: bool,
    /// No user exists yet, so the visitor is setting up this server.
    pub setup: bool,
}

pub async fn registration_handler(
    State(state): State<AppState>,
) -> Result<ApiResponse<RegistrationData>, AppError> {
    let setup = !users::any_exist(&state.db).await?;
    Ok(ApiResponse::ok(RegistrationData {
        open: setup || state.config.allow_registration,
        setup,
    }))
}

pub async fn register_handler(
    State(state): State<AppState>,
    ApiJson(payload): ApiJson<RegisterPayload>,
) -> Result<impl IntoResponse, AppError> {
    let (user, workspaces, token) = auth::register(
        &state.db,
        &payload.name,
        &payload.email,
        payload.password,
        state.config.session_ttl_hours,
        state.config.allow_registration,
    )
    .await?;

    Ok((
        StatusCode::CREATED,
        [(header::SET_COOKIE, login_cookie(&state.config, &token))],
        Json(ApiResponse::ok(AccountData::new(user, workspaces))),
    ))
}

pub async fn login_handler(
    State(state): State<AppState>,
    ApiJson(payload): ApiJson<LoginPayload>,
) -> Result<impl IntoResponse, AppError> {
    let (user, token) = auth::login(
        &state.db,
        &state.login_limiter,
        &payload.email,
        payload.password,
        state.config.session_ttl_hours,
    )
    .await?;

    Ok((
        [(header::SET_COOKIE, login_cookie(&state.config, &token))],
        ApiResponse::ok(LoginData { user: user.into() }),
    ))
}

pub async fn me_handler(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<ApiResponse<AccountData>, AppError> {
    let workspaces = workspaces::find_by_user_id(&state.db, user.id).await?;

    Ok(ApiResponse::ok(AccountData::new(user, workspaces)))
}

pub async fn logout_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    if let Some(token) = session_token(&headers, &state.config) {
        auth::logout(&state.db, token).await?;
    }

    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, session_cookie(&state.config, "", 0))],
    ))
}
