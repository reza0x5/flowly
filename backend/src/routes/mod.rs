use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware::from_fn_with_state,
    routing::{get, patch, post, put},
};
use tower_http::trace::TraceLayer;

use crate::{
    handlers::{
        accounts,
        auth::{login_handler, logout_handler, me_handler, register_handler},
        categories, debts,
        health::health,
        summary,
        transactions, workspaces,
    },
    middleware::auth::csrf::csrf_middleware,
    state::AppState,
};

const MAX_BODY_BYTES: usize = 1024 * 1024;

pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api/v1", api_routes(&state))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn api_routes(state: &AppState) -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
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
        .layer(from_fn_with_state(state.clone(), csrf_middleware))
}
