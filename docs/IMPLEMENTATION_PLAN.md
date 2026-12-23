> **Arsip.** Dokumen ini mengacu pada PRD lama yang sudah dihapus. Rencana yang berlaku ada di [PLAN.md](PLAN.md).

# Flowly v1.0 — Implementation Plan

This plan maps `PRD.md` (the source of truth) to milestones, modules,
migrations, API endpoints, tests, configuration, and commands. Where the PRD
leaves a detail open, the chosen minimal behavior is listed under
[Decisions on ambiguities](#decisions-on-ambiguities) so it can be reviewed
before the relevant phase.

## 1. Repository inspection (M0)

Findings before implementation:

- `backend/`: Cargo package with `edition = "2024"`, no dependencies, a
  three-line `src/main.rs` printing "Hello, world!", and no migrations or
  tests. Nested Git repository with no commits.
- `frontend/`: untouched Astro 7.5 starter ("Astro Basics") with strict
  TypeScript config, starter `Layout.astro`, `Welcome.astro`, and `index.astro`.
  Nested Git repository with one initial commit.
- No `README.md`, `docker-compose.yml`, `.env.example`, migrations, or
  PostgreSQL configuration existed. The project root is not a Git repository.
- Verified toolchain: Rust/Cargo 1.100.1, Node 24.17.0 / npm 11.13.0
  (Astro requires Node `>=22.23.4`), Docker 29.10.2 / Compose v5.8.1, internet
  access to crates.io, npm, and Docker Hub. No host `psql`; PostgreSQL runs via
  Docker.

## 2. Milestones

The user's phases map onto PRD milestones as follows. Each milestone ends with
formatting, compilation, tests, and a summary before the next begins.

| Phase | PRD milestone | Deliverable                                                        | Status |
| ----- | ------------- | ------------------------------------------------------------------ | ------ |
| 0     | M0 + M1       | Inspection, plan, skeleton, config validation, DB connectivity, health endpoint, response/error envelope, Astro dev proxy | Done, accepted |
| 1     | M2            | PostgreSQL schema migration: tables, constraints, FKs, indexes, trigger, migration tests, deployment prep | Implemented, awaiting review |
| 2     | M3            | Registration, login, logout, `/auth/me`, Argon2id hashing, server-side sessions, CSRF protection, workspaces list/read/rename | Next (requires approval) |
| 3     | M4            | Accounts and categories APIs: create, list, read, update, archive, derived balances, workspace authorization | Planned |
| 4     | M5            | Transaction domain logic and APIs: income, expense, transfer, update, delete, filters, locking, concurrency | Planned |
| 5     | M6            | Dashboard and report APIs with date-range validation and inclusive filtering | Planned |
| 6     | M7            | Astro pages, navigation, workspace selector, API client, loading/empty/error states, settings | Planned |
| 7     | M8            | Integration tests for all PRD §10.2/§10.3 cases, CSRF and isolation tests, frontend tests, bug fixes | Planned |
| 8     | M9            | Production static serving from Axum, API 404 behavior, final docs (deployment, backups) | Planned |

## 3. Modules and files

### Backend (`backend/src/`)

Already present (Phase 0, with Phase 1 updates):

- `main.rs` — load `.env`, init tracing, validate config, connect pool, apply
  pending SQLx migrations, bind listener, serve router with graceful shutdown.
- `lib.rs` — exposes modules and the embedded `MIGRATOR`.
- `config/mod.rs` — `Config`, `AppEnv`, `ConfigError`; pure `from_source` for
  tests, `from_env` for runtime. Includes validated `APP_TIMEZONE`
  (default `Asia/Jakarta`).
- `state.rs` — `AppState { db: PgPool, config: Arc<Config> }`.
- `response.rs` — `ApiResponse<T>` success envelope.
- `errors/mod.rs` — `AppError` with status/code mapping and safe error body.
- `routes/mod.rs` — `/api/v1` router, 1 MiB body limit, `TraceLayer`.
- `handlers/health.rs` — DB-backed health check.
- `handlers/mod.rs`.

Added in later phases:

- `models/` — domain and row structs (`User`, `Workspace`, `Account`,
  `Category`, `Transaction`, session types, validated enums).
- `repositories/` — SQL only: users, sessions, workspaces, accounts,
  categories, transactions, reports. Shared balance/cash-flow SQL used by
  account detail, dashboard, and reports.
- `services/` — business rules and transactions: auth, workspaces, accounts,
  categories, transactions (lock + validate + write), dashboard, reports; pure
  calculation/validation functions kept unit-testable.
- `middleware/` — session auth extractor (`CurrentUser`), workspace
  membership/owner checks helper, CSRF origin check for unsafe methods.
- `handlers/` — thin HTTP layer per resource, request DTO validation, response
  mapping.
- `routes/` — register all `/api/v1` routes, auth middleware, production static
  serving and API 404 fallback (M9).
- `errors/` — add custom JSON/path/query rejection mapping so malformed
  requests use the standard error envelope.

### Frontend (`frontend/`)

- `astro.config.mjs` — static output, `/api` dev proxy (done).
- `src/layouts/` — base layout with nav, workspace selector, auth guard script,
  script slots.
- `src/components/` — shared form fields, modal/confirm, toast/error banner,
  empty/loading state, transaction row/form fields, summary cards.
- `src/lib/` (or `src/scripts/`) — `api.js` fetch wrapper (`credentials:
  "include"`, JSON, CSRF/Origin headers for unsafe methods, standard error
  parsing, handling 401/403/404/422/5xx/network), formatting helpers (IDR,
  dates), workspace state (in memory; no tokens in storage), form validators.
- `src/pages/` — `login`, `register`, `index` (dashboard), `transactions`,
  `transactions/new`, `accounts`, `categories`, `reports`, `settings`.
  Transaction editing reuses the form (e.g. `/transactions/{id}/edit` or
  inline edit panel; `/transactions/new` is required, edit route is an internal
  choice).
- `src/styles/` — single global stylesheet with design tokens and component
  styles.

## 4. Database migrations

Status: implemented in `backend/migrations/0001_initial_schema.sql` (Phase 1).
Location: `backend/migrations/`, embedded as `flowly::MIGRATOR` with
`sqlx::migrate!` and applied at startup before the listener binds. Forward-only;
no automatic down migrations. Schema tests live in
`backend/tests/database_schema.rs`.

Verification (local PostgreSQL 17 via Docker): migration applied successfully to
the empty local `flowly` database (`_sqlx_migrations` version 1, success), and
isolated test databases pass all constraint/isolation/uniqueness/type/date
tests.

### `0001_initial_schema.sql`

- `users`: UUID PK (`gen_random_uuid()`), `name VARCHAR(100) NOT NULL`
  (trimmed, non-empty enforced in service), `email VARCHAR(255) NOT NULL
  UNIQUE` (lowercased by service), `password_hash TEXT NOT NULL`, timestamps
  `TIMESTAMPTZ NOT NULL DEFAULT now()`.
- `workspaces`: UUID PK, `name VARCHAR(100) NOT NULL`, `type VARCHAR(20) NOT
  NULL CHECK (type IN ('personal','business'))`, `currency CHAR(3) NOT NULL
  DEFAULT 'IDR' CHECK (currency = 'IDR')`, timestamps.
- `workspace_members`: `(workspace_id, user_id)` PK, FKs to workspaces/users,
  `role VARCHAR(20) NOT NULL CHECK (role = 'owner')`, `joined_at TIMESTAMPTZ
  NOT NULL DEFAULT now()`, index on `user_id`.
- `accounts`: UUID PK, `workspace_id UUID NOT NULL REFERENCES workspaces(id)`,
  `name VARCHAR(100) NOT NULL`, `type VARCHAR(30) NOT NULL CHECK (type IN
  ('cash','bank','e_wallet'))`, `opening_balance BIGINT NOT NULL DEFAULT 0
  CHECK (opening_balance >= 0)`, `is_active BOOLEAN NOT NULL DEFAULT true`,
  timestamps, `UNIQUE (workspace_id, id)`, index `(workspace_id, is_active)`.
- `categories`: UUID PK, `workspace_id` FK, `name VARCHAR(100) NOT NULL`,
  `type VARCHAR(20) NOT NULL CHECK (type IN ('income','expense'))`,
  `is_active BOOLEAN NOT NULL DEFAULT true`, timestamps, `UNIQUE (workspace_id,
  id)`, index `(workspace_id, type, is_active)`, partial unique index on
  `(workspace_id, type, lower(name)) WHERE is_active` to keep active names
  case-insensitively unique per workspace and type.
- `transactions`: UUID PK, `workspace_id` FK, `type VARCHAR(20) NOT NULL CHECK
  (type IN ('income','expense','transfer'))`, nullable `account_id`,
  `category_id`, `from_account_id`, `to_account_id`; `amount BIGINT NOT NULL
  CHECK (amount > 0)`; `description TEXT`; `transaction_date DATE NOT NULL`;
  `created_by UUID NOT NULL REFERENCES users(id)`; timestamps.
  - Composite FKs `(workspace_id, account_id)`, `(workspace_id, category_id)`,
    `(workspace_id, from_account_id)`, `(workspace_id, to_account_id)` to the
    composite unique keys on accounts/categories (`MATCH SIMPLE`; rows with
    NULL columns are not checked).
  - Type/field CHECK constraints for income, expense, and transfer, including
    `from_account_id <> to_account_id`; `account_id = from_account_id` or
    `account_id = to_account_id` is prevented by the type checks.
  - Trigger `check_transaction_category_type` (BEFORE INSERT OR UPDATE):
    income requires an income category, expense requires an expense category;
    defense-in-depth alongside mandatory service validation.
  - Indexes: `(workspace_id, transaction_date DESC)`, `(workspace_id,
    account_id, transaction_date DESC)`, `(workspace_id, category_id,
    transaction_date DESC)`, `(workspace_id, from_account_id)`,
    `(workspace_id, to_account_id)`.
- `sessions`: UUID PK, `user_id UUID NOT NULL REFERENCES users(id) ON DELETE
  CASCADE`, `token_hash TEXT NOT NULL UNIQUE`, `expires_at TIMESTAMPTZ NOT
  NULL`, `created_at TIMESTAMPTZ NOT NULL DEFAULT now()`, `last_seen_at
  TIMESTAMPTZ`, index `(user_id, expires_at)`.
- Verification (done): apply migration to empty DB, re-run migrator
  (idempotent), inspect constraints/indexes, test invalid type/amount/
  cross-workspace/category-type rows, category uniqueness, archived reference
  preservation, and DATE stability across database session timezones.

### Rollback / reset strategy

- Local development: `docker compose down -v` and recreate, or create a new
  database; migrations re-apply from scratch.
- Deployed environments: keep the previous database backup and fix forward
  with a new migration; no down migrations are shipped. Backups documented in
  M9.

## 5. API endpoints (base `/api/v1`)

| Method | Path | Phase | Notes |
| ------ | ---- | ----- | ----- |
| GET | `/health` | 0 | Done: DB connectivity check |
| POST | `/auth/register` | 2 | 201; user + 2 workspaces + memberships + categories + session atomically; sets cookie |
| POST | `/auth/login` | 2 | 200; generic 401 on failure; new session + cookie |
| POST | `/auth/logout` | 2 | 204; revoke current session, clear cookie (CSRF protected) |
| GET | `/auth/me` | 2 | Current user + workspace summaries |
| GET | `/workspaces` | 2 | Workspaces where user is a member |
| GET | `/workspaces/{workspace_id}` | 2 | Membership required |
| PATCH | `/workspaces/{workspace_id}` | 2 | Owner only; name only; type/currency immutable |
| GET | `/workspaces/{workspace_id}/accounts` | 3 | `include_archived` (default false); balances from ledger |
| POST | `/workspaces/{workspace_id}/accounts` | 3 | 201; name, type, opening_balance (>= 0) |
| GET | `/accounts/{account_id}` | 3 | Membership resolved via join; 404 outside scope |
| PATCH | `/accounts/{account_id}` | 3 | name and/or type; opening balance immutable |
| DELETE | `/accounts/{account_id}` | 3 | Archive (`is_active=false`), 204 |
| GET | `/workspaces/{workspace_id}/categories` | 3 | `type`, `include_archived` filters |
| POST | `/workspaces/{workspace_id}/categories` | 3 | 201; name, type |
| PATCH | `/categories/{category_id}` | 3 | name only; type immutable |
| DELETE | `/categories/{category_id}` | 3 | Archive, 204; historical references preserved |
| GET | `/workspaces/{workspace_id}/transactions` | 4 | Filters: type, account_id, category_id, start_date, end_date, page, limit, sort; pagination metadata |
| POST | `/workspaces/{workspace_id}/transactions` | 4 | 201; income/expense/transfer; locked + validated in one DB transaction |
| GET | `/transactions/{transaction_id}` | 4 | Member of transaction's workspace only |
| PATCH | `/transactions/{transaction_id}` | 4 | Full replacement payload; reverse old effect, lock old+new accounts, validate, write atomically |
| DELETE | `/transactions/{transaction_id}` | 4 | 204; validate reversal, write atomically |
| GET | `/workspaces/{workspace_id}/dashboard` | 5 | `start_date`, `end_date`; total balance (all accounts incl. archived), period totals, recent transactions, cash-flow series |
| GET | `/workspaces/{workspace_id}/reports/cash-flow` | 5 | Required start/end, `group_by=day|month` |
| GET | `/workspaces/{workspace_id}/reports/income` | 5 | Required start/end; totals grouped by category |
| GET | `/workspaces/{workspace_id}/reports/expenses` | 5 | Required start/end; totals grouped by category |

Common rules:

- All protected endpoints require a valid session; unauthorized → 401.
- Workspace-scoped access requires membership; resources outside scope return
  404 to avoid enumeration. Only the owner role exists in v1.0.
- Pagination: `page >= 1` default 1, `limit` default 20 max 100; invalid values
  → 422. Ordering for lists: `transaction_date DESC, created_at DESC, id DESC`.
- List responses include pagination metadata (`page`, `limit`, `total`,
  `total_pages`).
- Dates are strict `YYYY-MM-DD` calendar dates; invalid dates and
  `start_date > end_date` → 422. Range filters are inclusive.
- Unknown/malformed JSON, bad UUIDs, wrong types, missing fields → 400
  `BAD_REQUEST` in the standard envelope; semantic failures → 422
  `VALIDATION_ERROR` with `details` for field-level errors where practical.

## 6. Financial integrity implementation (Phase 4)

- **Derived balances only** (no cached balance column). One shared SQL
  aggregation/repository function computes balances for account lists/detail
  and dashboard; pure Rust helpers mirror the formula for unit tests.
- **Balance formula**: `opening_balance + income(account) - expense(account) +
  transfer_in(to_account) - transfer_out(from_account)`. Workspace total sums
  all accounts, including archived accounts.
- **Cash flow**: `income - expense` filtered by inclusive `transaction_date`
  range; transfers excluded.
- **Create**: begin transaction → lock affected account rows with `SELECT ...
  FOR UPDATE` ordered by `id` (one row for income/expense, two sorted rows for
  transfer) → verify membership, active accounts, active category with matching
  type, source != destination, positive i64 amount, and that source balance
  after the operation is >= 0 → insert → commit. Any validation failure rolls
  back.
- **Update**: load existing transaction inside authorized workspace → determine
  union of old and new affected accounts → lock all in `ORDER BY id` → compute
  balances with old effect reversed → validate new payload (including active
  accounts/categories and non-negative balances) → update row → commit.
- **Delete**: load existing in scope → lock affected account(s) in `ORDER BY
  id` → compute balance with effect reversed → reject if negative → delete →
  commit.
- **Overflow**: use checked `i64` arithmetic; reject operations whose resulting
  balance or totals would leave the `BIGINT` range (422).
- **Concurrency**: row locks serialize competing expenses/transfers on the
  same account; tested with two concurrent requests against real PostgreSQL.
- Archived accounts/categories are rejected for new selections; historical
  rows keep references and archived accounts remain in total balance.

## 7. Configuration and commands

- Environment variables, defaults, and validation: see `README.md`,
  `.env.example`, and future-production `.env.production.example` (PRD §8.4
  variables plus local Docker `POSTGRES_*` vars; `APP_TIMEZONE` defaults to
  `Asia/Jakarta`).
- `docker compose up -d db` — local PostgreSQL.
- `cd backend && cargo run` — applies pending migrations and serves the API on
  `APP_HOST:APP_PORT`.
- `cd backend && cargo test` — unit + integration tests (needs PostgreSQL);
  schema tests create/drop isolated temporary databases.
- `cd backend && cargo fmt --check && cargo clippy --all-targets -- -D
  warnings`.
- `cd frontend && npm install && npm run dev` — Astro with `/api` proxy.
- `cd frontend && npm run build` — static output in `frontend/dist`.
- `docker compose -f docker-compose.prod.yml --env-file .env.production config`
  — validate future production Compose configuration (not deployed).
- Repo structure: single root-level Git repository containing `PRD.md`,
  `docs/`, `.env.example`, `.env.production.example`, `docker-compose.yml`,
  `docker-compose.prod.yml`, `backend/` (with Dockerfile and migrations), and
  `frontend/`.

## 8. Tests

- **Unit tests**: config validation (done); pure domain functions for balance
  arithmetic, cash-flow calculation, transaction type/field validation,
  category type matching, transfer source/destination rules, date-range and
  amount validation; error envelope mapping.
- **Integration tests** (real PostgreSQL):
  - Phase 1 schema tests (done, `tests/database_schema.rs`): isolated temporary
    databases; migration apply/idempotency; required tables/column types/
    indexes/trigger; valid income/expense/transfer; invalid field combinations
    and amounts; cross-workspace references; category type mismatch; active
    category case-insensitive uniqueness and archived-name reuse; duplicate
    email/workspace membership/session hash; session cascade; archived
    account/category historical references; DATE stability across session
    timezones.
  - Future product integration tests (Phase 2+, not implemented yet):
    - registration atomicity (user, Personal + Business workspaces,
      memberships, seeded categories), duplicate email, default categories;
    - login, logout, `/auth/me`, expired/revoked session rejection, cookie
      flags, CSRF origin rejection;
    - workspace isolation: Personal vs Business, other-user access, guessed
      UUIDs → 404;
    - account CRUD/archive and balance computation; category CRUD/archive,
      type immutability, duplicate-name conflict;
    - income/expense/transfer creation and effects; invalid category type;
      insufficient balance; archived account/category rejection;
      cross-workspace account/category IDs rejected;
    - transaction update (including type changes), delete,
      insufficient-balance reversal rejection;
    - dashboard totals and defaults, report date filtering inclusivity,
      transfers excluded from income/expense breakdowns;
    - required financial cases A–H from PRD §10.3, including Case H
      concurrent spending (at most one of two 80,000 expenses against a 100,000
      balance succeeds; final balance never negative);
    - production static serving and API 404 behavior (M9).
- **Frontend tests** (Phase 7): login/registration validation, workspace
  switching resets state, transaction form fields change by type, loading/empty
  states, API error display, transaction filters, dashboard rendering from API
  totals. Tooling to be chosen in Phase 7 (lightweight JS logic tests plus
  browser-level smoke checks; avoid a UI framework).

## 9. Decisions on ambiguities (review before relevant phase)

These follow PRD §0.1 rule 12 ("choose the safest minimal behavior"):

1. **Workspace names & seeds**: registration creates workspaces named
   "Personal" and "Business" with the PRD §5.3 suggested categories. No default
   accounts are created (PRD leaves this optional).
2. **Archived resources**: creating or updating a transaction must reference
   active accounts and an active category. Existing transactions can still be
   deleted (if balance reversal is valid) even when their account/category was
   archived. Archived accounts remain readable via account detail/list with
   `include_archived=true` and in all historical totals.
3. **Transaction PATCH is full replacement**: same type-specific fields as
   create (plus id/created_at/updated_at returned). This matches PRD §6.7
   "Accept the same type-specific fields as create" and keeps balance
   validation unambiguous. `description` may be omitted/null.
4. **CSRF strategy (Phase 2, not implemented yet)**: `HttpOnly`,
   `SameSite=Lax` session cookie (`Secure` required in production) plus
   middleware that rejects unsafe methods (`POST`, `PATCH`, `PUT`, `DELETE`)
   unless the request `Origin` header matches an explicitly configured
   trusted-origin allowlist. Do not use a wildcard. Account for the Astro
   development proxy: requests proxied from the dev frontend carry the dev
   frontend origin (for example `http://localhost:4321`) while `/api` is
   forwarded to Axum; production origins are configured explicitly for the
   chosen deployed exposure. Session tokens are never exposed to frontend
   JavaScript (not readable by JS and never placed in `localStorage`/
   `sessionStorage`); only the cookie carries the raw token and only its
   cryptographic hash is stored in `sessions.token_hash`. Logout is idempotent
   (clears cookie, revokes session if present) and CSRF-protected.
5. **Auth input rules**: name trimmed, 1–100 chars; email trimmed, lowercased,
   basic format check, max 255; password 8–128 chars. Invalid login always
   returns generic 401. Session token: 32 cryptographically random bytes
   (base64url), stored only as SHA-256 hash; TTL from `SESSION_TTL_HOURS`;
   expired sessions rejected and deleted lazily. `/auth/me` returns 401 when
   unauthenticated.
6. **Category uniqueness**: active category names are case-insensitively unique
   per workspace + type (partial unique index); archived names may be reused.
   Duplicate create/rename → 409. Transaction type/category mismatch is
   validated in services and backed by a DB trigger.
7. **Archive semantics**: `DELETE /accounts/{id}` and
   `DELETE /categories/{id}` set `is_active=false` and return 204; already
   archived resources remain 204. No unarchive/restore endpoint (not in PRD).
   Account opening balance is not editable via PATCH after creation.
8. **Transaction list filters**: `account_id` matches income/expense
   `account_id` or transfer `from_account_id`/`to_account_id`; `category_id`
   matches income/expense only. `sort` accepts only
   `transaction_date_desc` (other values → 422).
9. **Dashboard/report conventions**: calendar-date boundaries use
   `APP_TIMEZONE`, which defaults to `Asia/Jakarta` (validated IANA timezone).
   Transaction dates are timezone-less calendar dates (`DATE`,
   `chrono::NaiveDate`, API `YYYY-MM-DD`) and must never shift through UTC
   conversion. Dashboard defaults: missing `start_date` = first day of the
   current month in `APP_TIMEZONE`; missing `end_date` = current calendar date
   in `APP_TIMEZONE`. `cash_flow_series` uses daily buckets and the dashboard
   period is capped at 366 days (422 if larger). Recent transactions limit is
   5, ordered `transaction_date DESC, created_at DESC, id DESC`. Reports require
   both dates; `group_by` defaults to `day`; max range 366 days for `day`, 3660
   days for `month`. Empty days are not invented—series follows PRD table/series
   shape with buckets for each day/month in range filled with zeros for
   charting. Balance breakdown endpoints include archived categories by name
   (historical accuracy). `total_balance` is a single value including all
   accounts. `TIMESTAMPTZ` creation/update timestamps remain UTC instants and
   are formatted for display using the application timezone policy.
10. **Transactions filter list & detail shape**: transactions return type,
    amount, description, transaction_date, account/category/from/to IDs and
    display names, timestamps. Reports return `{period, buckets/categories,
    totals}` as defined in Phase 5 implementation and documented in README.
11. **Charts**: dashboard/report charts use lightweight inline SVG/CSS bars
    fed by API series instead of adding Chart.js; PRD only requires a chart
    library if one is used.
12. **Settings page**: shows profile info read-only (no profile-update API in
    PRD) and allows workspace rename via `PATCH /workspaces/{id}`; logout
    action. Workspace selector stores active workspace ID client-side only
    (e.g. `localStorage` for a non-secret UI preference is unnecessary; keep
    in memory and default to Personal, or use URL query; decision in Phase 6
    without storing session tokens in web storage).
13. **Static serving (M9)**: in production, Axum serves `/api/v1/*`; unknown
    API paths return the JSON 404 envelope, never frontend HTML. Non-API paths
    fall back to Astro static files/`index.html` (client-side auth redirect).

Any change to these decisions should be raised before the corresponding phase
starts.

## 10. Homelab deployment preparation (Phase 1, not deployed)

Detailed runbook and remaining prerequisites: `docs/DEPLOYMENT.md`.

- Development and production keep separate configuration: `.env` +
  `docker-compose.yml` locally; `.env.production` (ignored by Git, created from
  `.env.production.example`) + `docker-compose.prod.yml` on the future Ubuntu
  Server.
- `backend/Dockerfile` builds a single production image containing the Rust +
  Axum backend and the static Astro build (`npm run build`), matching the PRD
  production architecture where Axum serves both `/api/v1/*` and static files.
- `docker-compose.prod.yml` defines internal `db` and `app` services on a
  bridge network, PostgreSQL with persistent named volume `flowly_pgdata_prod`
  and no published port, health checks, `restart: unless-stopped`, and
  environment-based configuration. App publish address defaults to loopback;
  no public exposure/reverse proxy/TLS/DNS is configured.
- Frontend/backend communication: development retains the Astro `/api` proxy to
  `BACKEND_URL`; production uses same-origin relative `/api/v1` requests, so no
  localhost/dev IP is embedded in production code. A future split deployment
  can add an explicit configurable API base prefix without changing routes.
- Migrations: SQLx migrations are forward-only and applied on backend startup.
  Use `pg_dump` custom-format backups and `pg_restore` for logical migration or
  restore; never rely on copying an active Docker volume directory. Production
  rollback strategy is backup + fix-forward migration.
- No deployment, server IP/domain assumption, Cloudflare Tunnel, reverse proxy
  configuration, DNS change, or public access is part of Phase 1. Full product
  deployment remains blocked on later product phases and the prerequisites in
  `docs/DEPLOYMENT.md`.
