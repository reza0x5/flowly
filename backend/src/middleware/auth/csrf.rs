use axum::{
    Json,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::state::AppState;

/// Rejects state-changing requests whose `Origin` is not explicitly trusted.
pub async fn csrf_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let trusted = request.method().is_safe()
        || request
            .headers()
            .get(header::ORIGIN)
            .and_then(|origin| origin.to_str().ok())
            .is_some_and(|origin| {
                state
                    .config
                    .trusted_origins
                    .iter()
                    .any(|trusted| trusted.eq_ignore_ascii_case(origin))
            });

    if trusted {
        return next.run(request).await;
    }

    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({
            "success": false,
            "error": {
                "code": "CSRF_INVALID",
                "message": "CSRF invalid origin"
            }
        })),
    )
        .into_response()
}
