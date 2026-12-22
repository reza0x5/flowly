use axum::{
    extract::FromRequestParts,
    http::{Request, header, Method},
    middleware::Next,
    response::Response,
    BoxError,
};
use tower::Service;
use std::sync::Arc;

use crate::config::Config;

pub async fn csrf_middleware(
    mut request: Request,
    next: Next,
    config: Arc<Config>,
) -> Result<Response, Response> {
    let method = request.method().clone();

    // Safe methods always pass through
    if method == Method::GET
        || method == Method::HEAD
        || method == Method::OPTIONS
    {
        return Ok(next.run(request).await);
    }

    // Unsafe methods: check Origin header
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|o| o.to_str().ok())
        .map(|s| s.to_lowercase());

    if let Some(origin) = origin {
        let mut matched = false;
        for trusted in &config.trusted_origins {
            if origin == *trusted {
                matched = true;
                break;
            }
        }

        if matched {
            return Ok(next.run(request).await);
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
    ).into_response())
}
