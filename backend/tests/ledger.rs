mod common;

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{ORIGIN, Reply, app, send};
use serde_json::{Value, json};
use sqlx::PgPool;

struct User {
    app: Router,
    cookie: String,
    personal: String,
    business: String,
}

impl User {
    async fn register(db: &PgPool, email: &str) -> Self {
        let app = app(db.clone());
        let body = json!({ "name": "Tes", "email": email, "password": "rahasia-123" });
        let reply = common::post(&app, "/auth/register", "", body).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
        let id = |i: usize| text(&reply.body["data"]["workspaces"][i]["id"]);
        Self {
            personal: id(0),
            business: id(1),
            cookie: reply.cookie().to_string(),
            app,
        }
    }

    async fn call(&self, method: Method, workspace: &str, path: &str, body: Value) -> Reply {
        let path = format!("/workspaces/{workspace}{path}");
        send(&self.app, method, &path, Some(ORIGIN), &self.cookie, body).await
    }

    async fn get(&self, workspace: &str, path: &str) -> Value {
        let reply = self.call(Method::GET, workspace, path, Value::Null).await;
        assert_eq!(reply.status, StatusCode::OK, "{path}: {}", reply.body);
        reply.body["data"].clone()
    }

    async fn create(&self, workspace: &str, path: &str, body: Value) -> String {
        let reply = self.call(Method::POST, workspace, path, body).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{path}: {}", reply.body);
        text(&reply.body["data"]["id"])
    }

    async fn account(&self, workspace: &str, name: &str, opening_balance: i64) -> String {
        let body = json!({ "name": name, "type": "e_wallet", "opening_balance": opening_balance });
        self.create(workspace, "/accounts", body).await
    }

    async fn category(&self, workspace: &str, kind: &str) -> String {
        let all = self.get(workspace, "/categories").await;
        let found = all.as_array().unwrap().iter().find(|c| c["type"] == kind);
        text(&found.unwrap()["id"])
    }

    async fn balance(&self, account: &str) -> i64 {
        let all = self.get(&self.personal, "/accounts").await;
        let found = all.as_array().unwrap().iter().find(|a| a["id"] == account);
        found.unwrap()["balance"].as_i64().unwrap()
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_string()
}

fn entry(kind: &str, account: &str, category: &str, amount: i64) -> Value {
    json!({
        "type": kind, "account_id": account, "category_id": category,
        "amount": amount, "transaction_date": "2026-12-22"
    })
}

fn transfer(from: &str, to: &str, amount: i64) -> Value {
    json!({
        "type": "transfer", "from_account_id": from, "to_account_id": to,
        "amount": amount, "transaction_date": "2026-12-23"
    })
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn balances_follow_create_replace_and_delete(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let cash = user.account(ws, "Tunai", 100).await;
    let bank = user.account(ws, "Bank", 0).await;
    let income = user.category(ws, "income").await;
    let expense = user.category(ws, "expense").await;

    user.create(ws, "/transactions", entry("income", &cash, &income, 1000))
        .await;
    let spend = user
        .create(ws, "/transactions", entry("expense", &cash, &expense, 300))
        .await;
    let moved = user
        .create(ws, "/transactions", transfer(&cash, &bank, 500))
        .await;
    assert_eq!(
        (user.balance(&cash).await, user.balance(&bank).await),
        (300, 500)
    );

    let path = format!("/transactions/{spend}");
    let reply = user
        .call(Method::PUT, ws, &path, transfer(&bank, &cash, 200))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["category_id"], Value::Null);
    assert_eq!(
        (user.balance(&cash).await, user.balance(&bank).await),
        (800, 300)
    );

    let path = format!("/transactions/{moved}");
    let reply = user.call(Method::DELETE, ws, &path, Value::Null).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(
        (user.balance(&cash).await, user.balance(&bank).await),
        (1300, -200)
    );
    let again = user.call(Method::DELETE, ws, &path, Value::Null).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);

    let path = format!("/accounts/{cash}");
    let patch = json!({ "opening_balance": 0, "is_active": false });
    let reply = user.call(Method::PATCH, ws, &path, patch).await;
    assert_eq!(reply.body["data"]["balance"], 1200);
    assert_eq!(reply.body["data"]["name"], "Tunai");
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn other_users_and_workspaces_are_out_of_reach(db: PgPool) {
    let owner = User::register(&db, "a@example.com").await;
    let intruder = User::register(&db, "b@example.com").await;
    let ws = &owner.personal;
    let cash = owner.account(ws, "Tunai", 0).await;
    let income = owner.category(ws, "income").await;
    let id = owner
        .create(ws, "/transactions", entry("income", &cash, &income, 1000))
        .await;
    let debt = json!({ "name": "Motor", "total": 100 });
    let debt = owner.create(ws, "/debts", debt).await;
    let body = entry("income", &cash, &income, 1);

    let resources = [
        (
            Method::PATCH,
            format!("/accounts/{cash}"),
            json!({ "name": "x" }),
        ),
        (
            Method::PATCH,
            format!("/categories/{income}"),
            json!({ "name": "x" }),
        ),
        (Method::PUT, format!("/transactions/{id}"), body.clone()),
        (Method::DELETE, format!("/transactions/{id}"), Value::Null),
        (
            Method::PUT,
            format!("/debts/{debt}"),
            json!({ "name": "x", "total": 1 }),
        ),
        (Method::DELETE, format!("/debts/{debt}"), Value::Null),
    ];
    let collections = [
        (Method::PATCH, String::new(), json!({ "name": "x" })),
        (Method::GET, "/accounts".to_string(), Value::Null),
        (
            Method::POST,
            "/accounts".to_string(),
            json!({ "name": "x", "type": "cash" }),
        ),
        (Method::GET, "/categories".to_string(), Value::Null),
        (
            Method::POST,
            "/categories".to_string(),
            json!({ "name": "x", "type": "income" }),
        ),
        (Method::GET, "/transactions".to_string(), Value::Null),
        (Method::GET, "/summary".to_string(), Value::Null),
        (Method::GET, "/debts".to_string(), Value::Null),
        (Method::GET, "/transactions.csv".to_string(), Value::Null),
        (
            Method::POST,
            "/debts".to_string(),
            json!({ "name": "x", "total": 1 }),
        ),
        (Method::POST, "/transactions".to_string(), body.clone()),
    ];
    for (method, path, body) in resources.iter().chain(&collections) {
        let reply = intruder.call(method.clone(), ws, path, body.clone()).await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{method} {path}");
    }
    // A valid workspace in the path must not open resources from another one.
    for (method, path, body) in &resources {
        for (user, workspace) in [(&intruder, &intruder.personal), (&owner, &owner.business)] {
            let reply = user
                .call(method.clone(), workspace, path, body.clone())
                .await;
            assert_eq!(reply.status, StatusCode::NOT_FOUND, "{method} {path}");
        }
    }
    let reply = owner
        .call(Method::POST, &owner.business, "/transactions", body)
        .await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);

    let anonymous = User {
        cookie: String::new(),
        ..intruder
    };
    for (method, path, body) in resources.iter().chain(&collections) {
        let reply = anonymous.call(method.clone(), ws, path, body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
    assert_eq!(owner.balance(&cash).await, 1000);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn invalid_transactions_are_rejected(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let cash = user.account(ws, "Tunai", 0).await;
    let bank = user.account(ws, "Bank", 0).await;
    let foreign = user.account(&user.business, "Kas Usaha", 0).await;
    let income = user.category(ws, "income").await;
    let expense = user.category(ws, "expense").await;
    let with = |key: &str, value: Value| {
        let mut body = entry("income", &cash, &income, 1);
        body[key] = value;
        body
    };

    for (field, body) in [
        ("amount", with("amount", json!(0))),
        ("amount", with("amount", json!(1_000_000_000_001_i64))),
        ("description", with("description", json!("x".repeat(501)))),
        ("description", with("description", json!("a\0b"))),
        (
            "transaction_date",
            with("transaction_date", json!("9999-01-01")),
        ),
        ("category_id", with("category_id", json!(expense))),
        ("account_id", with("account_id", json!(foreign))),
        ("to_account_id", transfer(&cash, &cash, 1)),
        ("to_account_id", transfer(&cash, &foreign, 1)),
    ] {
        let reply = user.call(Method::POST, ws, "/transactions", body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
        assert_eq!(reply.body["error"]["details"]["field"], field);
    }
    for body in [
        with("amount", json!(1.5)),
        with("transaction_date", json!("2026-02-30")),
        with("type", json!("gift")),
        with("account_id", Value::Null),
    ] {
        let reply = user.call(Method::POST, ws, "/transactions", body).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.body["error"]["code"], "BAD_REQUEST");
    }
    assert_eq!(
        (user.balance(&cash).await, user.balance(&bank).await),
        (0, 0)
    );
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn archived_items_only_stay_on_existing_transactions(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let cash = user.account(ws, "Tunai", 0).await;
    let bank = user.account(ws, "Bank", 0).await;
    let income = user.category(ws, "income").await;
    let id = user
        .create(ws, "/transactions", entry("income", &cash, &income, 10))
        .await;
    let other = user
        .create(ws, "/transactions", transfer(&bank, &cash, 5))
        .await;

    for path in [format!("/accounts/{cash}"), format!("/categories/{income}")] {
        let reply = user
            .call(Method::PATCH, ws, &path, json!({ "is_active": false }))
            .await;
        assert_eq!(reply.body["data"]["is_active"], false);
    }
    let body = entry("income", &cash, &income, 20);
    let created = user
        .call(Method::POST, ws, "/transactions", body.clone())
        .await;
    assert_eq!(created.status, StatusCode::UNPROCESSABLE_ENTITY);
    let replaced = user
        .call(
            Method::PUT,
            ws,
            &format!("/transactions/{id}"),
            body.clone(),
        )
        .await;
    assert_eq!(replaced.status, StatusCode::OK, "{}", replaced.body);
    let borrowed = user
        .call(Method::PUT, ws, &format!("/transactions/{other}"), body)
        .await;
    assert_eq!(borrowed.body["error"]["details"]["field"], "category_id");
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn category_names_are_unique_while_active(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let body = json!({ "name": "Kopi", "type": "expense" });
    let id = user.create(ws, "/categories", body.clone()).await;
    let shout = json!({ "name": "KOPI", "type": "expense" });
    let reply = user.call(Method::POST, ws, "/categories", shout).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);

    let path = format!("/categories/{id}");
    user.call(Method::PATCH, ws, &path, json!({ "is_active": false }))
        .await;
    user.create(ws, "/categories", body).await;
    let restore = user
        .call(Method::PATCH, ws, &path, json!({ "is_active": true }))
        .await;
    assert_eq!(restore.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn transactions_can_be_filtered_and_paged(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let cash = user.account(ws, "Tunai", 0).await;
    let bank = user.account(ws, "Bank", 0).await;
    let income = user.category(ws, "income").await;
    user.create(ws, "/transactions", entry("income", &cash, &income, 1))
        .await;
    user.create(ws, "/transactions", entry("income", &bank, &income, 2))
        .await;
    user.create(ws, "/transactions", transfer(&bank, &cash, 3))
        .await;

    let bank_only = format!("account_id={bank}");
    let by_category = format!("category_id={income}");
    for (query, expected) in [
        ("", vec![3, 2, 1]),
        ("type=income", vec![2, 1]),
        (bank_only.as_str(), vec![3, 2]),
        (by_category.as_str(), vec![2, 1]),
        ("start=2026-12-23", vec![3]),
        ("start=2026-12-22&end=2026-12-22", vec![2, 1]),
        ("limit=2&page=2", vec![1]),
        ("page=4294967295&limit=100", vec![]),
    ] {
        let page = user.get(ws, &format!("/transactions?{query}")).await;
        let amounts: Vec<i64> = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["amount"].as_i64().unwrap())
            .collect();
        assert_eq!(amounts, expected, "{query}");
        assert_eq!(page["has_more"], false, "{query}");
    }
    let first = user.get(ws, "/transactions?limit=2").await;
    assert_eq!(first["has_more"], true);

    for query in ["page=0", "limit=101", "start=2026-12-23&end=2026-12-22"] {
        let path = format!("/transactions?{query}");
        let reply = user.call(Method::GET, ws, &path, Value::Null).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
    }
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn workspace_can_be_renamed(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let body = json!({ "name": " Toko Budi " });
    let reply = user.call(Method::PATCH, &user.business, "", body).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body["data"]["name"], "Toko Budi");
    assert_eq!(reply.body["data"]["type"], "business");
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn summary_matches_hand_calculated_totals(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let cash = user.account(ws, "Tunai", 1000).await;
    let bank = user.account(ws, "Bank", 0).await;
    let income = user.category(ws, "income").await;
    let expense = user.category(ws, "expense").await;
    for (date, mut body) in [
        ("2026-11-30", entry("income", &cash, &income, 7)),
        ("2026-12-01", entry("income", &cash, &income, 500)),
        ("2026-12-31", entry("income", &bank, &income, 40)),
        ("2026-12-31", entry("expense", &cash, &expense, 200)),
        ("2026-12-15", transfer(&cash, &bank, 300)),
        ("2027-01-01", entry("expense", &cash, &expense, 9)),
    ] {
        body["transaction_date"] = json!(date);
        user.create(ws, "/transactions", body).await;
    }
    let archive = json!({ "is_active": false });
    user.call(Method::PATCH, ws, &format!("/accounts/{bank}"), archive)
        .await;

    let month = user
        .get(ws, "/summary?start=2026-12-01&end=2026-12-31")
        .await;
    assert_eq!(month["total_balance"], 1000 + 7 + 500 + 40 - 200 - 9);
    assert_eq!(month["total_income"], 540);
    assert_eq!(month["total_expense"], 200);
    assert_eq!(month["net_cash_flow"], 340);
    assert_eq!(month["group_by"], "day");
    let series = month["series"].as_array().unwrap();
    assert_eq!(series.len(), 31);
    assert_eq!(
        series[0],
        json!({ "date": "2026-12-01", "income": 500, "expense": 0 })
    );
    assert_eq!(
        series[14],
        json!({ "date": "2026-12-15", "income": 0, "expense": 0 })
    );
    assert_eq!(
        series[30],
        json!({ "date": "2026-12-31", "income": 40, "expense": 200 })
    );
    assert_eq!(month["income_by_category"][0]["total"], 540);
    assert_eq!(month["expense_by_category"][0]["category_id"], expense);
    assert_eq!(month["expense_by_category"].as_array().unwrap().len(), 1);

    // Partial months must not leak transactions from outside the range.
    let wide = user
        .get(ws, "/summary?start=2026-11-30&end=2027-02-15")
        .await;
    assert_eq!(wide["group_by"], "month");
    assert_eq!(
        wide["series"],
        json!([
            { "date": "2026-11-01", "income": 7, "expense": 0 },
            { "date": "2026-12-01", "income": 540, "expense": 200 },
            { "date": "2027-01-01", "income": 0, "expense": 9 },
            { "date": "2027-02-01", "income": 0, "expense": 0 },
        ])
    );

    let other = user.get(&user.business, "/summary").await;
    assert_eq!(other["total_balance"], 0);
    assert_eq!(other["income_by_category"], json!([]));
    for query in [
        "start=2026-12-02&end=2026-12-01",
        "start=2000-01-01&end=2026-01-01",
    ] {
        let path = format!("/summary?{query}");
        let reply = user.call(Method::GET, ws, &path, Value::Null).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{query}");
    }
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn debt_follows_its_payments(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    let ws = &user.personal;
    let cash = user.account(ws, "Tunai", 1000).await;
    let expense = user.category(ws, "expense").await;
    let body = json!({
        "name": "Motor", "total": 900, "monthly_amount": 300, "first_due_date": "2020-01-31"
    });
    let debt = user.create(ws, "/debts", body).await;
    let elsewhere = json!({ "name": "Modal", "total": 5 });
    let elsewhere = user.create(&user.business, "/debts", elsewhere).await;
    let pay = |amount: i64, debt: &str| {
        let mut body = entry("expense", &cash, &expense, amount);
        body["debt_id"] = json!(debt);
        body
    };

    let id = user.create(ws, "/transactions", pay(400, &debt)).await;
    user.create(ws, "/transactions", entry("expense", &cash, &expense, 50))
        .await;
    let state = user.get(ws, "/debts").await[0].clone();
    assert_eq!(
        (&state["paid"], &state["remaining"]),
        (&json!(400), &json!(500))
    );
    assert_eq!(state["next_amount"], 200);
    assert_eq!(state["next_due_date"], "2020-02-29");
    assert_eq!(state["overdue_installments"], 2);
    assert_eq!(user.balance(&cash).await, 550);

    let history = user.get(ws, &format!("/transactions?debt_id={debt}")).await;
    assert_eq!(history["items"].as_array().unwrap().len(), 1);
    assert_eq!(history["items"][0]["debt_id"], debt);

    let reply = user
        .call(Method::POST, ws, "/transactions", pay(1, &elsewhere))
        .await;
    assert_eq!(reply.body["error"]["details"]["field"], "debt_id");

    let path = format!("/transactions/{id}");
    user.call(Method::PUT, ws, &path, pay(900, &debt)).await;
    let state = user.get(ws, "/debts").await[0].clone();
    assert_eq!(
        (&state["remaining"], &state["next_due_date"]),
        (&json!(0), &Value::Null)
    );

    // Deleting the debt keeps the money that was really spent.
    let reply = user
        .call(Method::DELETE, ws, &format!("/debts/{debt}"), Value::Null)
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT);
    assert_eq!(user.balance(&cash).await, 50);
    let all = user.get(ws, "/transactions").await;
    assert_eq!(all["items"].as_array().unwrap().len(), 2);
    assert!(
        all["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["debt_id"].is_null())
    );
}

#[sqlx::test(migrator = "flowly::MIGRATOR")]
async fn invalid_debts_are_rejected(db: PgPool) {
    let user = User::register(&db, "a@example.com").await;
    for (field, body) in [
        ("name", json!({ "name": " ", "total": 1 })),
        ("total", json!({ "name": "x", "total": 0 })),
        (
            "monthly_amount",
            json!({ "name": "x", "total": 5, "monthly_amount": 6 }),
        ),
        (
            "monthly_amount",
            json!({ "name": "x", "total": 1201, "monthly_amount": 1 }),
        ),
        (
            "first_due_date",
            json!({ "name": "x", "total": 5, "monthly_amount": 1 }),
        ),
        (
            "first_due_date",
            json!({ "name": "x", "total": 5, "first_due_date": "9999-01-01" }),
        ),
    ] {
        let reply = user
            .call(Method::POST, &user.personal, "/debts", body)
            .await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
        assert_eq!(reply.body["error"]["details"]["field"], field);
    }
}
