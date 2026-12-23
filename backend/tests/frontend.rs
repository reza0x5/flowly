mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use common::app_with;
use http_body_util::BodyExt;
use serde_json::json;
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn pages_are_served_without_hiding_api_errors(db: PgPool) {
    let dist = std::env::temp_dir().join(format!("flowly-dist-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(dist.join("debts")).unwrap();
    std::fs::create_dir_all(dist.join("_astro")).unwrap();
    for (file, body) in [
        ("index.html", "home"),
        ("debts/index.html", "debts"),
        ("404.html", "lost"),
        ("_astro/app.js", "js"),
    ] {
        std::fs::write(dist.join(file), body).unwrap();
    }
    let app = app_with(db, |config| config.frontend_dist_path = dist.clone());

    for (path, status, body, cache) in [
        ("/", StatusCode::OK, "home", "no-cache"),
        ("/debts/", StatusCode::OK, "debts", "no-cache"),
        ("/nope", StatusCode::NOT_FOUND, "lost", "no-store"),
        (
            "/%2e%2e/%2e%2e/etc/passwd",
            StatusCode::NOT_FOUND,
            "lost",
            "no-store",
        ),
        (
            "/_astro/app.js",
            StatusCode::OK,
            "js",
            "public, max-age=31536000, immutable",
        ),
        (
            "/api/v1/nope",
            StatusCode::NOT_FOUND,
            "NOT_FOUND",
            "no-store",
        ),
        ("/api/nope", StatusCode::NOT_FOUND, "NOT_FOUND", "no-store"),
        ("/api/v1/health", StatusCode::OK, "ok", "no-store"),
    ] {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), status, "{path}");
        assert_eq!(response.headers()[header::CACHE_CONTROL], cache, "{path}");
        assert!(
            response
                .headers()
                .contains_key(header::CONTENT_SECURITY_POLICY)
        );
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains(body), "{path}: {text}");
    }
    std::fs::remove_dir_all(dist).unwrap();
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn csv_export_lists_transactions_by_name(db: PgPool) {
    let app = app_with(db, |_| {});
    let body = json!({ "name": "Tes", "email": "a@example.com", "password": "rahasia-123" });
    let user = common::post(&app, "/auth/register", "", body).await;
    let base = format!(
        "/workspaces/{}",
        user.body["data"]["workspaces"][0]["id"].as_str().unwrap()
    );
    let mut ids = Vec::new();
    for (path, body) in [
        (
            "accounts",
            json!({ "name": "Dompet; \"utama\"", "type": "cash" }),
        ),
        ("accounts", json!({ "name": "Bank", "type": "bank" })),
    ] {
        let reply = common::post(&app, &format!("{base}/{path}"), user.cookie(), body).await;
        ids.push(reply.body["data"]["id"].clone());
    }
    let transfer = json!({
        "type": "transfer", "from_account_id": ids[0], "to_account_id": ids[1],
        "amount": 5000, "description": "=cmd()", "transaction_date": "2026-12-23"
    });
    common::post(
        &app,
        &format!("{base}/transactions"),
        user.cookie(),
        transfer,
    )
    .await;

    let request = Request::get(format!("/api/v1{base}/transactions.csv"))
        .header(header::COOKIE, user.cookie())
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    assert_eq!(
        text.lines().nth(1).unwrap(),
        "2026-12-23;transfer;\"\";\"Dompet; \"\"utama\"\"\";\"Bank\";\"\";5000;\"'=cmd()\""
    );
}
