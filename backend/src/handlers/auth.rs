use axum::{
    extract::State,
    http::{StatusCode, HeaderMap, HeaderValue},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;

use crate::{
    errors::AppError,
    models::{User, AuthUser, WorkspaceSummary, Session},
    services::auth::{self, generate_session_token},
    repositories::{users, sessions, workspaces},
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct RegisterPayload {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginPayload {
    pub email: String,
    pub password: String,
}

fn cookie_header(token: &str, secure: bool, max_age: i64) -> String {
    let mut cookie = format!(
        "token={}; HttpOnly; Path=/; SameSite=Lax; Max-Age={}",
        token, max_age
    );
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

fn extract_token_hash_from_cookie(cookies: &HeaderMap, _state: &AppState) -> Result<String, AppError> {
    let cookie_header = cookies.get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    for cookie in cookie_header.split(';') {
        let cookie = cookie.trim();
        if let Some(rest) = cookie.strip_prefix("token=") {
            let token = rest.trim();
            // Compute SHA-256 hash of the token to look up in DB
            use sha2::{Sha256, Digest};
            let mut hasher = Sha256::new();
            hasher.update(token.as_bytes());
            let hash = hasher.finalize();
            // Manual hex encoding
            let token_hash = hash.iter().map(|b| format!("{:02x}", b)).collect();
            return Ok(token_hash);
        }
    }

    Err(AppError::Unauthorized("Missing session cookie".to_string()))
}

/// Register a new user
pub async fn register_handler(
    State(state): State<AppState>,
    Json(payload): Json<RegisterPayload>,
) -> Result<impl IntoResponse, AppError> {
    let (user, session) = auth::register(
        &state.db,
        &payload.name,
        &payload.email,
        &payload.password,
    )
    .await?;

    let token = session.token_hash.clone();

    let user_response = serde_json::json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
        "created_at": user.created_at,
        "updated_at": user.updated_at,
    });

    let workspace_summary = serde_json::json!({
        "id": "placeholder", // actual workspaces returned in me endpoint
        "name": "Personal",
        "type": "personal",
    });

    let response = serde_json::json!({
        "success": true,
        "data": {
            "user": user_response,
            "workspaces": [workspace_summary]
        }
    });

    let cookie = cookie_header(&token, state.config.session_cookie_secure, state.config.session_ttl_hours * 3600);

    Ok((
        StatusCode::CREATED,
        [(axum::http::header::SET_COOKIE, cookie)],
        Json(response),
    ))
}

/// Log in an existing user
pub async fn login_handler(
    State(state): State<AppState>,
    Json(payload): Json<LoginPayload>,
) -> Result<impl IntoResponse, AppError> {
    let session = auth::login(&state.db, &payload.email, &payload.password).await?;

    let token = session.token_hash.clone();

    let user = sqlx::query_as!(
        User,
        "SELECT id, name, email, password_hash, created_at, updated_at FROM users WHERE id = $1",
        session.user_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("DB error fetching user: {}", e);
        AppError::Internal(e.to_string())
    })?;

    let user = user.ok_or_else(|| AppError::Unauthorized("User not found".to_string()))?;

    let user_response = serde_json::json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
        "created_at": user.created_at,
        "updated_at": user.updated_at,
    });

    let response = serde_json::json!({
        "success": true,
        "data": {
            "user": user_response
        }
    });

    let cookie = cookie_header(&token, state.config.session_cookie_secure, state.config.session_ttl_hours * 3600);

    Ok((
        StatusCode::OK,
        [(axum::http::header::SET_COOKIE, cookie)],
        Json(response),
    ))
}

/// Get the current authenticated user
pub async fn me_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let token_hash = extract_token_hash_from_cookie(&headers, &state)?;

    let (user, workspaces) = auth::get_me(&state.db, &token_hash).await?;

    let user_response = serde_json::json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
        "created_at": user.created_at,
        "updated_at": user.updated_at,
    });

    let workspace_responses: Vec<serde_json::Value> = workspaces
        .into_iter()
        .map(|w| serde_json::json!({
            "id": w.id,
            "name": w.name,
            "type": match w.r#type {
                crate::models::WorkspaceType::Personal => "personal",
                crate::models::WorkspaceType::Business => "business",
            }
        }))
        .collect();

    let response = serde_json::json!({
        "success": true,
        "data": {
            "user": user_response,
            "workspaces": workspace_responses
        }
    });

    Ok((StatusCode::OK, Json(response)))
}

/// Log out a user
pub async fn logout_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    let token_hash = match extract_token_hash_from_cookie(&headers, &state) {
        Ok(h) => h,
        Err(_) => {
            // No cookie present - still idempotent, just return 204 with clear cookie
            let cookie = format!("token=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0{}", if state.config.session_cookie_secure { "; Secure" } else { "" });
            return Ok((
                StatusCode::NO_CONTENT,
                [(axum::http::header::SET_COOKIE, cookie)],
                Json(serde_json::json!({})),
            ));
        }
    };

    auth::logout(&state.db, &token_hash).await?;

    let cookie = format!("token=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0{}", if state.config.session_cookie_secure { "; Secure" } else { "" });

    Ok((
        StatusCode::NO_CONTENT,
        [(axum::http::header::SET_COOKIE, cookie)],
        Json(serde_json::json!({})),
    ))
}