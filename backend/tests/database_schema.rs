use std::{str::FromStr, time::Duration};

use chrono::NaiveDate;
use flowly::MIGRATOR;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use uuid::Uuid;

fn database_url() -> String {
    dotenvy::dotenv().ok();
    std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set; copy .env.example to .env and start PostgreSQL")
}

struct TestDatabase {
    admin: PgPool,
    pool: PgPool,
    name: String,
}

impl TestDatabase {
    async fn create() -> Self {
        let options = PgConnectOptions::from_str(&database_url()).expect("valid DATABASE_URL");
        let admin = PgPool::connect_with(options.clone())
            .await
            .expect("connect to base database");
        let name = format!("flowly_test_{}", Uuid::new_v4().simple());

        // Internal test identifier (UUID hex only); safe to interpolate.
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE \"{name}\"")))
            .execute(&admin)
            .await
            .expect("create isolated test database");

        let pool = PgPoolOptions::new()
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options.database(&name))
            .await
            .expect("connect to isolated test database");

        MIGRATOR.run(&pool).await.expect("apply migrations");
        Self { admin, pool, name }
    }

    async fn cleanup(self) {
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
            self.name
        )))
        .execute(&self.admin)
        .await
        .expect("drop isolated test database");
        self.admin.close().await;
    }
}

struct Fixture {
    user_id: Uuid,
    workspace_id: Uuid,
    other_workspace_id: Uuid,
    account_id: Uuid,
    second_account_id: Uuid,
    other_account_id: Uuid,
    income_category_id: Uuid,
    expense_category_id: Uuid,
    other_income_category_id: Uuid,
    other_expense_category_id: Uuid,
}

async fn insert_user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO users (name, email, password_hash)
         VALUES ('Test User', $1, 'password-hash')
         RETURNING id",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

async fn insert_account(
    pool: &PgPool,
    workspace_id: Uuid,
    name: &str,
    account_type: &str,
    opening_balance: i64,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO accounts (workspace_id, name, type, opening_balance)
         VALUES ($1, $2, $3, $4)
         RETURNING id",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(account_type)
    .bind(opening_balance)
    .fetch_one(pool)
    .await
    .expect("insert account")
}

async fn insert_category(
    pool: &PgPool,
    workspace_id: Uuid,
    name: &str,
    category_type: &str,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO categories (workspace_id, name, type)
         VALUES ($1, $2, $3)
         RETURNING id",
    )
    .bind(workspace_id)
    .bind(name)
    .bind(category_type)
    .fetch_one(pool)
    .await
    .expect("insert category")
}

#[allow(clippy::too_many_arguments)]
async fn insert_transaction(
    pool: &PgPool,
    workspace_id: Uuid,
    created_by: Uuid,
    transaction_type: &str,
    account_id: Option<Uuid>,
    category_id: Option<Uuid>,
    from_account_id: Option<Uuid>,
    to_account_id: Option<Uuid>,
    amount: i64,
    transaction_date: &str,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO transactions (
             workspace_id, type, account_id, category_id, from_account_id,
             to_account_id, amount, description, transaction_date, created_by
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'test', $8::date, $9)
         RETURNING id",
    )
    .bind(workspace_id)
    .bind(transaction_type)
    .bind(account_id)
    .bind(category_id)
    .bind(from_account_id)
    .bind(to_account_id)
    .bind(amount)
    .bind(transaction_date)
    .bind(created_by)
    .fetch_one(pool)
    .await
}

async fn seed_fixture(pool: &PgPool) -> Fixture {
    let user_id = insert_user(pool, "owner@example.com").await;

    let workspace_id: Uuid = sqlx::query_scalar(
        "INSERT INTO workspaces (name, type) VALUES ('Personal', 'personal') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .expect("insert personal workspace");

    let other_workspace_id: Uuid = sqlx::query_scalar(
        "INSERT INTO workspaces (name, type) VALUES ('Business', 'business') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .expect("insert business workspace");

    for workspace in [workspace_id, other_workspace_id] {
        sqlx::query(
            "INSERT INTO workspace_members (workspace_id, user_id, role)
             VALUES ($1, $2, 'owner')",
        )
        .bind(workspace)
        .bind(user_id)
        .execute(pool)
        .await
        .expect("insert owner membership");
    }

    let account_id = insert_account(pool, workspace_id, "Cash", "cash", 100_000).await;
    let second_account_id = insert_account(pool, workspace_id, "Bank", "bank", 25_000).await;
    let other_account_id =
        insert_account(pool, other_workspace_id, "Business Bank", "bank", 50_000).await;

    let income_category_id = insert_category(pool, workspace_id, "Salary", "income").await;
    let expense_category_id = insert_category(pool, workspace_id, "Food", "expense").await;
    let other_income_category_id =
        insert_category(pool, other_workspace_id, "Sales", "income").await;
    let other_expense_category_id =
        insert_category(pool, other_workspace_id, "Operations", "expense").await;

    Fixture {
        user_id,
        workspace_id,
        other_workspace_id,
        account_id,
        second_account_id,
        other_account_id,
        income_category_id,
        expense_category_id,
        other_income_category_id,
        other_expense_category_id,
    }
}

#[tokio::test]
async fn migrations_apply_cleanly_and_create_expected_schema() {
    let db = TestDatabase::create().await;

    MIGRATOR
        .run(&db.pool)
        .await
        .expect("re-running recorded migrations is a no-op");

    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text
         FROM information_schema.tables
         WHERE table_schema = 'public'
         ORDER BY table_name",
    )
    .fetch_all(&db.pool)
    .await
    .expect("list tables");

    let mut expected_tables = vec![
        "_sqlx_migrations",
        "accounts",
        "categories",
        "debts",
        "sessions",
        "transactions",
        "users",
        "workspace_members",
        "workspaces",
    ];
    expected_tables.sort_unstable();
    assert_eq!(tables, expected_tables);

    for (table, column, expected_type) in [
        ("accounts", "opening_balance", "bigint"),
        ("transactions", "amount", "bigint"),
        ("transactions", "transaction_date", "date"),
        ("users", "created_at", "timestamp with time zone"),
        ("sessions", "expires_at", "timestamp with time zone"),
        ("sessions", "token_hash", "text"),
        ("categories", "is_active", "boolean"),
    ] {
        let data_type: String = sqlx::query_scalar(
            "SELECT data_type::text
             FROM information_schema.columns
             WHERE table_schema = 'public' AND table_name = $1 AND column_name = $2",
        )
        .bind(table)
        .bind(column)
        .fetch_one(&db.pool)
        .await
        .unwrap_or_else(|_| panic!("missing column {table}.{column}"));
        assert_eq!(data_type, expected_type, "{table}.{column}");
    }

    let indexes: Vec<String> =
        sqlx::query_scalar("SELECT indexname::text FROM pg_indexes WHERE schemaname = 'public'")
            .fetch_all(&db.pool)
            .await
            .expect("list indexes");

    for expected_index in [
        "users_email_unique",
        "workspace_members_user_id_idx",
        "accounts_workspace_id_id_unique",
        "accounts_workspace_id_is_active_idx",
        "categories_workspace_id_id_unique",
        "categories_workspace_id_type_is_active_idx",
        "categories_active_name_unique_idx",
        "transactions_workspace_date_idx",
        "transactions_workspace_account_date_idx",
        "transactions_workspace_category_date_idx",
        "transactions_workspace_from_account_idx",
        "transactions_workspace_to_account_idx",
        "sessions_token_hash_unique",
        "sessions_user_id_expires_at_idx",
    ] {
        assert!(
            indexes.iter().any(|index| index == expected_index),
            "missing index {expected_index}"
        );
    }

    let triggers: Vec<String> =
        sqlx::query_scalar("SELECT tgname::text FROM pg_trigger WHERE NOT tgisinternal")
            .fetch_all(&db.pool)
            .await
            .expect("list triggers");
    assert!(
        triggers
            .iter()
            .any(|name| name == "transactions_check_category_type")
    );

    db.cleanup().await;
}

#[tokio::test]
async fn valid_transactions_archived_references_and_calendar_dates_are_preserved() {
    let db = TestDatabase::create().await;
    let fx = seed_fixture(&db.pool).await;

    let income_id = insert_transaction(
        &db.pool,
        fx.workspace_id,
        fx.user_id,
        "income",
        Some(fx.account_id),
        Some(fx.income_category_id),
        None,
        None,
        50_000,
        "2026-12-31",
    )
    .await
    .expect("valid income");

    insert_transaction(
        &db.pool,
        fx.workspace_id,
        fx.user_id,
        "expense",
        Some(fx.account_id),
        Some(fx.expense_category_id),
        None,
        None,
        20_000,
        "2026-12-31",
    )
    .await
    .expect("valid expense");

    insert_transaction(
        &db.pool,
        fx.workspace_id,
        fx.user_id,
        "transfer",
        None,
        None,
        Some(fx.account_id),
        Some(fx.second_account_id),
        10_000,
        "2026-12-31",
    )
    .await
    .expect("valid transfer");

    sqlx::query("UPDATE accounts SET is_active = false WHERE id = $1")
        .bind(fx.account_id)
        .execute(&db.pool)
        .await
        .expect("archive account");
    sqlx::query("UPDATE categories SET is_active = false WHERE id = $1")
        .bind(fx.income_category_id)
        .execute(&db.pool)
        .await
        .expect("archive category");

    let linked: i64 = sqlx::query_scalar(
        "SELECT count(*)
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id AND a.workspace_id = t.workspace_id
         JOIN categories c ON c.id = t.category_id AND c.workspace_id = t.workspace_id
         WHERE t.workspace_id = $1 AND t.account_id = $2 AND t.category_id = $3",
    )
    .bind(fx.workspace_id)
    .bind(fx.account_id)
    .bind(fx.income_category_id)
    .fetch_one(&db.pool)
    .await
    .expect("historical references remain readable");
    assert_eq!(linked, 1);

    let account_transactions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM transactions WHERE workspace_id = $1 AND account_id = $2",
    )
    .bind(fx.workspace_id)
    .bind(fx.account_id)
    .fetch_one(&db.pool)
    .await
    .expect("count historical account transactions");
    assert_eq!(account_transactions, 2);

    assert!(
        sqlx::query("DELETE FROM accounts WHERE id = $1")
            .bind(fx.account_id)
            .execute(&db.pool)
            .await
            .is_err(),
        "referenced account must not be hard-deleted"
    );
    assert!(
        sqlx::query("DELETE FROM categories WHERE id = $1")
            .bind(fx.income_category_id)
            .execute(&db.pool)
            .await
            .is_err(),
        "referenced category must not be hard-deleted"
    );

    for timezone in ["UTC", "Asia/Jakarta", "America/New_York"] {
        let mut connection = db.pool.acquire().await.expect("acquire connection");
        // Fixed timezone names from the array above; safe to interpolate.
        sqlx::query(sqlx::AssertSqlSafe(format!("SET TIME ZONE '{timezone}'")))
            .execute(&mut *connection)
            .await
            .expect("set session timezone");

        let date: NaiveDate =
            sqlx::query_scalar("SELECT transaction_date FROM transactions WHERE id = $1")
                .bind(income_id)
                .fetch_one(&mut *connection)
                .await
                .expect("decode transaction date");
        assert_eq!(
            date,
            NaiveDate::from_ymd_opt(2026, 12, 31).expect("valid date"),
            "calendar date shifted under timezone {timezone}"
        );

        let text: String =
            sqlx::query_scalar("SELECT transaction_date::text FROM transactions WHERE id = $1")
                .bind(income_id)
                .fetch_one(&mut *connection)
                .await
                .expect("read transaction date as text");
        assert_eq!(text, "2026-12-31", "date text shifted under {timezone}");
    }

    db.cleanup().await;
}

#[tokio::test]
async fn invalid_transaction_combinations_and_cross_workspace_references_are_rejected() {
    let db = TestDatabase::create().await;
    let fx = seed_fixture(&db.pool).await;

    let attempts: Vec<(&str, Result<Uuid, sqlx::Error>)> = vec![
        (
            "zero amount",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                Some(fx.account_id),
                Some(fx.income_category_id),
                None,
                None,
                0,
                "2026-12-22",
            )
            .await,
        ),
        (
            "negative amount",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "expense",
                Some(fx.account_id),
                Some(fx.expense_category_id),
                None,
                None,
                -100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "income missing account",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                None,
                Some(fx.income_category_id),
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "income missing category",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                Some(fx.account_id),
                None,
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "income with transfer fields",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                Some(fx.account_id),
                Some(fx.income_category_id),
                Some(fx.account_id),
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "expense missing category",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "expense",
                Some(fx.account_id),
                None,
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "transfer missing source",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "transfer",
                None,
                None,
                None,
                Some(fx.account_id),
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "transfer missing destination",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "transfer",
                None,
                None,
                Some(fx.account_id),
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "transfer with account_id",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "transfer",
                Some(fx.account_id),
                None,
                Some(fx.account_id),
                Some(fx.second_account_id),
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "transfer with category_id",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "transfer",
                None,
                Some(fx.expense_category_id),
                Some(fx.account_id),
                Some(fx.second_account_id),
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "transfer same source and destination",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "transfer",
                None,
                None,
                Some(fx.account_id),
                Some(fx.account_id),
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "income with expense category",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                Some(fx.account_id),
                Some(fx.expense_category_id),
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "expense with income category",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "expense",
                Some(fx.account_id),
                Some(fx.income_category_id),
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "unknown transaction type",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "refund",
                Some(fx.account_id),
                Some(fx.income_category_id),
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "cross-workspace account reference",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                Some(fx.other_account_id),
                Some(fx.income_category_id),
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "cross-workspace category reference",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "income",
                Some(fx.account_id),
                Some(fx.other_income_category_id),
                None,
                None,
                100,
                "2026-12-22",
            )
            .await,
        ),
        (
            "transfer across workspaces",
            insert_transaction(
                &db.pool,
                fx.workspace_id,
                fx.user_id,
                "transfer",
                None,
                None,
                Some(fx.account_id),
                Some(fx.other_account_id),
                100,
                "2026-12-22",
            )
            .await,
        ),
    ];

    for (label, result) in attempts {
        assert!(result.is_err(), "expected rejection: {label}");
    }

    insert_transaction(
        &db.pool,
        fx.other_workspace_id,
        fx.user_id,
        "expense",
        Some(fx.other_account_id),
        Some(fx.other_expense_category_id),
        None,
        None,
        100,
        "2026-12-22",
    )
    .await
    .expect("valid same-workspace transaction in the other workspace");

    assert!(
        sqlx::query(
            "INSERT INTO accounts (workspace_id, name, type, opening_balance)
             VALUES ($1, 'Negative', 'cash', -1)",
        )
        .bind(fx.workspace_id)
        .execute(&db.pool)
        .await
        .is_err(),
        "negative opening balance must be rejected"
    );

    assert!(
        sqlx::query("INSERT INTO workspaces (name, type) VALUES ('Invalid', 'shared')",)
            .execute(&db.pool)
            .await
            .is_err(),
        "invalid workspace type must be rejected"
    );

    assert!(
        sqlx::query(
            "INSERT INTO workspaces (name, type, currency) VALUES ('USD', 'personal', 'USD')",
        )
        .execute(&db.pool)
        .await
        .is_err(),
        "non-IDR workspace currency must be rejected"
    );

    assert!(
        sqlx::query(
            "INSERT INTO accounts (workspace_id, name, type) VALUES ($1, 'PayPal', 'paypal')",
        )
        .bind(fx.workspace_id)
        .execute(&db.pool)
        .await
        .is_err(),
        "invalid account type must be rejected"
    );

    assert!(
        sqlx::query(
            "INSERT INTO categories (workspace_id, name, type) VALUES ($1, 'Other', 'transfer')",
        )
        .bind(fx.workspace_id)
        .execute(&db.pool)
        .await
        .is_err(),
        "invalid category type must be rejected"
    );

    db.cleanup().await;
}

#[tokio::test]
async fn category_uniqueness_workspace_membership_and_sessions_constraints() {
    let db = TestDatabase::create().await;
    let fx = seed_fixture(&db.pool).await;

    let duplicate_active_category = sqlx::query(
        "INSERT INTO categories (workspace_id, name, type)
         VALUES ($1, 'food', 'expense')",
    )
    .bind(fx.workspace_id)
    .execute(&db.pool)
    .await;
    assert!(
        duplicate_active_category.is_err(),
        "active category names must be case-insensitively unique per workspace and type"
    );

    sqlx::query(
        "INSERT INTO categories (workspace_id, name, type)
         VALUES ($1, 'food', 'income')",
    )
    .bind(fx.workspace_id)
    .execute(&db.pool)
    .await
    .expect("same name is allowed for a different category type");

    sqlx::query(
        "INSERT INTO categories (workspace_id, name, type)
         VALUES ($1, 'food', 'expense')",
    )
    .bind(fx.other_workspace_id)
    .execute(&db.pool)
    .await
    .expect("same name is allowed in a different workspace");

    sqlx::query("UPDATE categories SET is_active = false WHERE id = $1")
        .bind(fx.expense_category_id)
        .execute(&db.pool)
        .await
        .expect("archive Food category");

    let new_category_id = insert_category(&db.pool, fx.workspace_id, "food", "expense").await;
    assert_ne!(new_category_id, fx.expense_category_id);

    assert!(
        sqlx::query(
            "INSERT INTO users (name, email, password_hash)
             VALUES ('Duplicate', 'owner@example.com', 'hash')",
        )
        .execute(&db.pool)
        .await
        .is_err(),
        "duplicate email must be rejected"
    );

    assert!(
        sqlx::query(
            "INSERT INTO workspace_members (workspace_id, user_id, role)
             VALUES ($1, $2, 'owner')",
        )
        .bind(fx.workspace_id)
        .bind(fx.user_id)
        .execute(&db.pool)
        .await
        .is_err(),
        "duplicate workspace membership must be rejected"
    );

    assert!(
        sqlx::query(
            "INSERT INTO workspace_members (workspace_id, user_id, role)
             VALUES ($1, $2, 'member')",
        )
        .bind(fx.other_workspace_id)
        .bind(insert_user(&db.pool, "other@example.com").await)
        .execute(&db.pool)
        .await
        .is_err(),
        "invalid workspace role must be rejected"
    );

    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at)
         VALUES ($1, 'session-hash-1', now() + interval '1 hour')",
    )
    .bind(fx.user_id)
    .execute(&db.pool)
    .await
    .expect("insert session");

    assert!(
        sqlx::query(
            "INSERT INTO sessions (user_id, token_hash, expires_at)
             VALUES ($1, 'session-hash-1', now() + interval '1 hour')",
        )
        .bind(fx.user_id)
        .execute(&db.pool)
        .await
        .is_err(),
        "duplicate session token hash must be rejected"
    );

    let disposable_user_id = insert_user(&db.pool, "disposable@example.com").await;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at)
         VALUES ($1, 'session-hash-2', now() + interval '1 hour')",
    )
    .bind(disposable_user_id)
    .execute(&db.pool)
    .await
    .expect("insert session for disposable user");

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(disposable_user_id)
        .execute(&db.pool)
        .await
        .expect("delete disposable user");

    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
        .bind(disposable_user_id)
        .fetch_one(&db.pool)
        .await
        .expect("count sessions");
    assert_eq!(remaining, 0, "deleting a user must cascade to sessions");

    db.cleanup().await;
}
