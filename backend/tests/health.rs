use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use flowly::{config::Config, routes, state::AppState};
use http_body_util::BodyExt;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

fn test_config() -> Config {
    Config {
        app_env: flowly::config::AppEnv::Development,
        host: "127.0.0.1".to_string(),
        port: 8080,
        database_url: "postgres://unused".to_string(),
        session_cookie_name: "flowly_session".to_string(),
        session_ttl_hours: 168,
        session_cookie_secure: false,
        frontend_dist_path: "../frontend/dist".into(),
        app_timezone: chrono_tz::Asia::Jakarta,
        trusted_origins: vec!["http://localhost:4321".to_string(), "http://127.0.0.1:4321".to_string()],
    }
}

async fn request_health(app: axum::Router) -> (StatusCode, serde_json::Value) {
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let json = serde_json::from_slice(&bytes).expect("json body");
    (status, json)
}

#[tokio::test]
async fn health_returns_ok_when_database_is_reachable() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set; copy .env.example to .env and start PostgreSQL");
    let db = PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&database_url)
        .await
        .expect("test database must be reachable; run `docker compose up -d db`");

    let app = routes::router(AppState {
        db,
        config: Arc::new(test_config()),
    });

    let (status, json) = request_health(app).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json,
        serde_json::json!({
            "success": true,
            "data": { "status": "ok", "database": "ok" }
        })
    );
}

#[tokio::test]
async fn health_returns_error_envelope_when_database_is_unreachable() {
    let db = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(200))
        .connect_lazy("postgres://flowly:flowly@127.0.0.1:1/flowly")
        .expect("valid database url");

    let app = routes::router(AppState {
        db,
        config: Arc::new(test_config()),
    });

    let (status, json) = request_health(app).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(json["success"], false);
    assert_eq!(json["error"]["code"], "SERVICE_UNAVAILABLE");
    assert!(json["error"]["message"].is_string());
}
