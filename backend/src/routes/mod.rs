use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware::{from_fn, from_fn_with_state},
    routing::{any, get, patch, post, put},
};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::{
    errors::AppError,
    handlers::{
        accounts,
        auth::{login_handler, logout_handler, me_handler, register_handler, registration_handler},
        categories, debts, export,
        health::health,
        summary, transactions, workspaces,
    },
    middleware::{auth::csrf::csrf_middleware, headers::response_headers},
    state::AppState,
};

const MAX_BODY_BYTES: usize = 1024 * 1024;

pub fn router(state: AppState) -> Router {
    let dist = &state.config.frontend_dist_path;
    let frontend = ServeDir::new(dist).not_found_service(ServeFile::new(dist.join("404.html")));

    Router::new()
        .nest("/api/v1", api_routes(&state))
        .route("/api/{*path}", any(unknown_api_path))
        .fallback_service(frontend)
        .layer(from_fn(response_headers))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn unknown_api_path() -> AppError {
    AppError::NotFound("Unknown API path".to_string())
}

fn api_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/auth/registration", get(registration_handler))
        .route("/auth/register", post(register_handler))
        .route("/auth/login", post(login_handler))
        .route("/auth/logout", post(logout_handler))
        .route("/auth/me", get(me_handler))
        .route("/workspaces/{workspace_id}", patch(workspaces::rename))
        .route(
            "/workspaces/{workspace_id}/accounts",
            get(accounts::list).post(accounts::create),
        )
        .route(
            "/workspaces/{workspace_id}/accounts/{id}",
            patch(accounts::update),
        )
        .route(
            "/workspaces/{workspace_id}/categories",
            get(categories::list).post(categories::create),
        )
        .route(
            "/workspaces/{workspace_id}/categories/{id}",
            patch(categories::update),
        )
        .route(
            "/workspaces/{workspace_id}/transactions",
            get(transactions::list).post(transactions::create),
        )
        .route(
            "/workspaces/{workspace_id}/transactions.csv",
            get(export::transactions_csv),
        )
        .route(
            "/workspaces/{workspace_id}/transactions/{id}",
            put(transactions::replace).delete(transactions::delete),
        )
        .route(
            "/workspaces/{workspace_id}/debts",
            get(debts::list).post(debts::create),
        )
        .route(
            "/workspaces/{workspace_id}/debts/{id}",
            put(debts::replace).delete(debts::delete),
        )
        .route("/workspaces/{workspace_id}/summary", get(summary::show))
        .fallback(unknown_api_path)
        .layer(from_fn_with_state(state.clone(), csrf_middleware))
}
