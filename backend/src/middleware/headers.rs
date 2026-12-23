use axum::{
    extract::Request,
    http::{HeaderValue, header},
    middleware::Next,
    response::Response,
};

/// Everything is same-origin; scripts and styles never come inline.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; img-src 'self' data:; \
     base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

pub async fn response_headers(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let cache = if path.starts_with("/api/") {
        "no-store"
    } else if path.starts_with("/_astro/") {
        // File names there contain a content hash.
        "public, max-age=31536000, immutable"
    } else {
        // Pages must be revalidated, or they would point at removed assets.
        "no-cache"
    };

    let mut response = next.run(request).await;
    let cache = if response.status().is_client_error() {
        "no-store"
    } else {
        cache
    };
    for (name, value) in [
        (header::CACHE_CONTROL, cache),
        (header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "same-origin"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}
