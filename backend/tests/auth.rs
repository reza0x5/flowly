mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{Reply, app, app_with, post, send};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn me(app: &Router, cookie: &str) -> Reply {
    send(app, Method::GET, "/auth/me", None, cookie, Value::Null).await
}

fn budi() -> Value {
    json!({ "name": " Budi ", "email": " Budi@Example.com ", "password": "rahasia-123" })
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn register_login_me_logout_flow(db: PgPool) {
    let app = app(db.clone());

    let registered = post(&app, "/auth/register", "", budi()).await;
    assert_eq!(
        registered.status,
        StatusCode::CREATED,
        "{}",
        registered.body
    );
    assert_eq!(registered.body["data"]["user"]["email"], "budi@example.com");
    assert_eq!(registered.body["data"]["user"]["name"], "Budi");
    for part in [
        "test_session=",
        "HttpOnly",
        "SameSite=Lax",
        "Max-Age=7200",
        "Secure",
    ] {
        assert!(registered.set_cookie.contains(part), "missing {part}");
    }

    let first = me(&app, registered.cookie()).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.body["data"], registered.body["data"]);
    assert_eq!(first.body["data"]["workspaces"][0]["type"], "personal");
    assert_eq!(first.body["data"]["workspaces"][1]["type"], "business");

    let categories: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT w.type, c.type, count(*) FROM categories c JOIN workspaces w ON w.id = c.workspace_id GROUP BY 1, 2 ORDER BY 1, 2",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    let counts: Vec<_> = categories
        .iter()
        .map(|(workspace, kind, count)| (workspace.as_str(), kind.as_str(), *count))
        .collect();
    assert_eq!(
        counts,
        [
            ("business", "expense", 11),
            ("business", "income", 4),
            ("personal", "expense", 12),
            ("personal", "income", 7),
        ]
    );

    let raw_token = registered.cookie().split_once('=').unwrap().1;
    let (stored, ttl_ok): (String, bool) = sqlx::query_as(
        "SELECT token_hash, expires_at BETWEEN now() + interval '119 minutes' AND now() + interval '2 hours' FROM sessions",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_ne!(stored, raw_token);
    assert!(ttl_ok);
    let stolen_hash = me(&app, &format!("test_session={stored}")).await;
    assert_eq!(stolen_hash.status, StatusCode::UNAUTHORIZED);

    let login = json!({ "email": "BUDI@example.com", "password": "rahasia-123" });
    let logged_in = post(&app, "/auth/login", "", login).await;
    assert_eq!(logged_in.status, StatusCode::OK);
    assert_eq!(me(&app, logged_in.cookie()).await.status, StatusCode::OK);

    let logged_out = post(&app, "/auth/logout", logged_in.cookie(), Value::Null).await;
    assert_eq!(logged_out.status, StatusCode::NO_CONTENT);
    assert!(logged_out.set_cookie.contains("Max-Age=0"));
    assert_eq!(
        me(&app, logged_in.cookie()).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(me(&app, registered.cookie()).await.status, StatusCode::OK);
    let repeated = post(&app, "/auth/logout", logged_in.cookie(), Value::Null).await;
    assert_eq!(repeated.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn bad_credentials_and_expired_sessions_are_rejected(db: PgPool) {
    let app = app(db.clone());
    let registered = post(&app, "/auth/register", "", budi()).await;

    let mut messages = Vec::new();
    for (email, password) in [
        ("budi@example.com", "salah-salah"),
        ("nobody@example.com", "rahasia-123"),
        ("not-an-email", "rahasia-123"),
    ] {
        let body = json!({ "email": email, "password": password });
        let reply = post(&app, "/auth/login", "", body).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
        messages.push(reply.body);
    }
    assert!(messages.windows(2).all(|pair| pair[0] == pair[1]));

    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(
        me(&app, registered.cookie()).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(me(&app, "").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn invalid_or_duplicate_registration_is_rejected(db: PgPool) {
    let app = app(db.clone());
    for (field, value) in [("name", " "), ("email", "budi"), ("password", "")] {
        let mut body = budi();
        body[field] = json!(value);
        let reply = post(&app, "/auth/register", "", body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(reply.body["error"]["details"]["field"], field);
    }

    assert_eq!(
        post(&app, "/auth/register", "", budi()).await.status,
        StatusCode::CREATED
    );
    let mut duplicate = budi();
    duplicate["email"] = json!("BUDI@EXAMPLE.COM");
    assert_eq!(
        post(&app, "/auth/register", "", duplicate).await.status,
        StatusCode::CONFLICT
    );
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn failed_registration_leaves_nothing_behind(db: PgPool) {
    sqlx::query("ALTER TABLE sessions ADD CONSTRAINT force_failure CHECK (false)")
        .execute(&db)
        .await
        .unwrap();
    let reply = post(&app(db.clone()), "/auth/register", "", budi()).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);

    let rows: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM users) + (SELECT count(*) FROM workspaces) + (SELECT count(*) FROM categories)",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(rows, 0);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn logout_reports_database_failure(db: PgPool) {
    let app = app(db.clone());
    let registered = post(&app, "/auth/register", "", budi()).await;
    db.close().await;
    let reply = post(&app, "/auth/logout", registered.cookie(), Value::Null).await;
    assert_eq!(reply.status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn untrusted_origins_cannot_change_state(db: PgPool) {
    let app = app(db.clone());
    for origin in [None, Some("null"), Some("https://evil.example")] {
        for path in ["/auth/register", "/auth/login", "/auth/logout"] {
            let reply = send(&app, Method::POST, path, origin, "", budi()).await;
            assert_eq!(reply.status, StatusCode::FORBIDDEN);
            assert_eq!(reply.body["error"]["code"], "CSRF_INVALID");
        }
    }
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(users, 0);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn only_the_first_user_can_register_by_default(db: PgPool) {
    let app = app_with(db.clone(), |config| config.allow_registration = false);
    let status = |app: Router| async move {
        let reply = send(
            &app,
            Method::GET,
            "/auth/registration",
            None,
            "",
            Value::Null,
        )
        .await;
        reply.body["data"].clone()
    };
    assert_eq!(
        status(app.clone()).await,
        json!({ "open": true, "setup": true })
    );

    let mut other = budi();
    other["email"] = json!("ani@example.com");
    let (first, second) = tokio::join!(
        post(&app, "/auth/register", "", budi()),
        post(&app, "/auth/register", "", other)
    );
    let mut results = [first.status, second.status];
    results.sort();
    assert_eq!(results, [StatusCode::CREATED, StatusCode::FORBIDDEN]);
    assert_eq!(status(app).await, json!({ "open": false, "setup": false }));
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn repeated_wrong_passwords_are_rate_limited(db: PgPool) {
    let app = app(db.clone());
    post(&app, "/auth/register", "", budi()).await;
    let wrong = json!({ "email": "budi@example.com", "password": "salah-salah" });
    for _ in 0..10 {
        let reply = post(&app, "/auth/login", "", wrong.clone()).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    }
    let right = json!({ "email": "BUDI@example.com", "password": "rahasia-123" });
    let blocked = post(&app, "/auth/login", "", right).await;
    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn password_reset_signs_out_every_device(db: PgPool) {
    use flowly::services::auth::reset_password;

    let app = app(db.clone());
    let registered = post(&app, "/auth/register", "", budi()).await;
    assert!(
        reset_password(&db, "budi@example.com", "pendek".into())
            .await
            .is_err()
    );
    assert!(
        reset_password(&db, "x@example.com", "password-baru".into())
            .await
            .is_err()
    );
    reset_password(&db, " Budi@Example.com ", "password-baru".into())
        .await
        .unwrap();

    assert_eq!(
        me(&app, registered.cookie()).await.status,
        StatusCode::UNAUTHORIZED
    );
    for (password, expected) in [
        ("rahasia-123", StatusCode::UNAUTHORIZED),
        ("password-baru", StatusCode::OK),
    ] {
        let body = json!({ "email": "budi@example.com", "password": password });
        assert_eq!(post(&app, "/auth/login", "", body).await.status, expected);
    }
}
