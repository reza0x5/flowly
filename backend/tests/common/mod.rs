#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use flowly::{
    config::{AppEnv, Config},
    routes,
    state::AppState,
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

pub const ORIGIN: &str = "http://localhost:4321";

pub fn app(db: PgPool) -> Router {
    app_with(db, |_| {})
}

pub fn app_with(db: PgPool, change: impl FnOnce(&mut Config)) -> Router {
    let mut config = Config {
        app_env: AppEnv::Development,
        host: "127.0.0.1".to_string(),
        port: 8080,
        database_url: "postgres://unused".to_string(),
        session_cookie_name: "test_session".to_string(),
        session_ttl_hours: 2,
        session_cookie_secure: true,
        frontend_dist_path: "../frontend/dist".into(),
        app_timezone: chrono_tz::Asia::Jakarta,
        trusted_origins: vec![ORIGIN.to_string()],
        allow_registration: true,
    };
    change(&mut config);
    routes::router(AppState::new(db, config))
}

pub struct Reply {
    pub status: StatusCode,
    pub set_cookie: String,
    pub body: Value,
}

impl Reply {
    pub fn cookie(&self) -> &str {
        self.set_cookie.split(';').next().unwrap()
    }
}

pub async fn send(
    app: &Router,
    method: Method,
    path: &str,
    origin: Option<&str>,
    cookie: &str,
    body: Value,
) -> Reply {
    let mut request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, format!("other=1; {cookie}"));
    if let Some(origin) = origin {
        request = request.header(header::ORIGIN, origin);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    Reply {
        status,
        set_cookie,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}

pub async fn post(app: &Router, path: &str, cookie: &str, body: Value) -> Reply {
    send(app, Method::POST, path, Some(ORIGIN), cookie, body).await
}
