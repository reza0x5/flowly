use axum::{
    Router, http::Method, routing::{get, post}, middleware::from_fn,
    body::Body, response::Response,
};
use tower_http::trace::TraceLayer;

use crate::{config::Config, handlers::auth::{register_handler, login_handler, me_handler, logout_handler}, state::AppState};

const MAX_BODY_BYTES: usize = 1024 * 1024;

pub fn router(state: AppState) -> Router {
    // Capture state by moving it into the closure
    let csrf_middleware = from_fn(move |request: axum::http::Request<Body>| {
        let config = state.config.clone();
        Box::pin(async move {
            csrf_check_inner(&config, &request).await.unwrap_or_else(|err| {
                err.into_response()
            })
        })
    });

    Router::new()
        .nest("/api/v1", api_routes(&state, csrf_middleware))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(TraceLayer::new_for_http())
}

async fn csrf_check_inner(config: &Config, request: &axum::http::Request<Body>) -> Result<Response, (axum::http::StatusCode, axum::Json<serde_json::Value>)> {
    use axum::http::method::Method;

    let method = request.method().clone();

    // Safe methods always pass through
    if method == Method::GET || method == Method::HEAD || method == Method::OPTIONS {
        return Ok(axum::response::Response::builder()
            .status(200)
            .body(Body::from(""))
            .unwrap());
    }

    // Unsafe methods: check Origin header
    let origin = request
        .headers()
        .get(axum::http::header::ORIGIN)
        .and_then(|o| o.to_str().ok())
        .map(|s| s.to_lowercase());

    if let Some(origin) = origin {
        for trusted in &config.trusted_origins {
            if origin == *trusted {
                return Ok(axum::response::Response::builder()
                    .status(200)
                    .body(Body::from(""))
                    .unwrap());
            }
        }
    }

    // Origin not in trusted list - reject
    let body = serde_json::json!({
        "success": false,
        "error": {
            "code": "CSRF_INVALID",
            "message": "CSRF invalid origin"
        }
    });
    Err((
        axum::http::StatusCode::FORBIDDEN,
        axum::Json(body),
    ))
}

fn api_routes(state: &AppState, csrf_middleware: from_fn::FromFn<impl Fn(axum::http::Request<Body>) -> BoxFuture<Result<Response, Response>> + Send + Clone + 'static>) -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register_handler))
        .route("/auth/login", post(login_handler))
        .route("/auth/logout", post(logout_handler))
        .route("/auth/me", get(me_handler))
        .layer(csrf_middleware)
}