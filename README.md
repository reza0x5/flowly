# Flowly

Flowly is a personal and small-business cash-flow management web application.
It keeps Personal and Business financial contexts separate, records income,
expenses, and transfers, and derives account balances and reports from
transaction history.

- Product contract and full requirements: [`PRD.md`](PRD.md)
- Implementation plan, decisions, and remaining phases:
  [`docs/IMPLEMENTATION_PLAN.md`](docs/IMPLEMENTATION_PLAN.md)
- Future homelab deployment, migration, and backup notes:
  [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md)

**Current status:** Phase 0 (project foundation) is accepted. Phase 1
(database foundation / PRD milestone M2) is implemented and verified:
PostgreSQL schema, SQLx migrations, constraints, indexes, migration tests, and
future deployment preparation. Authentication, transaction APIs, and product
UI features are not implemented yet; Phase 2 has not started.

## Stack

| Layer     | Technology                                                       |
| --------- | ---------------------------------------------------------------- |
| Backend   | Rust (edition 2024), Axum, Tokio, SQLx, PostgreSQL               |
| Frontend  | Astro (static output), HTML, CSS, lightweight JS                 |
| Database  | PostgreSQL 17 (local Docker container), UUID keys                |
| Money     | Integer IDR stored as `BIGINT` / Rust `i64`                      |
| Timezone  | Default `Asia/Jakarta` (`APP_TIMEZONE`), calendar-date safe dates |
| Migration | SQLx migrations (`backend/migrations/`) applied at startup       |

## Prerequisites

Verified with the versions below; newer compatible versions are fine.

- Rust 1.100.1 and Cargo (`rustc --version`)
- Node.js 24.17.0 and npm 11.13.0 (Astro requires Node `>=22.23.4`)
- Docker 29.10.2 with Docker Compose v5.8.1
- `curl` for quick API checks

No system PostgreSQL client is required for local development; PostgreSQL runs
in Docker. Production notes assume Docker/Compose is available on the future
server, but nothing is deployed yet.

## Local setup

1. Create your local environment file (never commit `.env`):

   ```sh
   cp .env.example .env
   ```

2. Start PostgreSQL:

   ```sh
   docker compose up -d db
   docker compose ps   # wait for "healthy"
   ```

3. Run the backend API from `backend/`:

   ```sh
   cd backend
   cargo run
   ```

   The backend loads `.env` from the repository root (or process environment),
   validates all configuration, applies pending SQLx migrations, and then
   starts listening. Check it:

   ```sh
   curl http://127.0.0.1:8080/api/v1/health
   # {"success":true,"data":{"status":"ok","database":"ok"}}
   ```

4. Run the Astro dev server from `frontend/`:

   ```sh
   cd frontend
   npm install
   npm run dev
   ```

   Astro serves the UI at <http://localhost:4321> and proxies `/api/*` to
   `BACKEND_URL` (default `http://127.0.0.1:8080`), so no CORS setup is needed.
   Verify the proxy with `curl http://localhost:4321/api/v1/health`.

To stop the local database: `docker compose down` (add `-v` to delete local
data). Local data lives in the `flowly_pgdata` Docker volume.

## Configuration

All variables are read from the process environment, falling back to `.env`.
Placeholders are in [`.env.example`](.env.example); a separate production
template is in [`.env.production.example`](.env.production.example). Startup
fails with a clear error (never echoing secret values) if configuration is
invalid.

| Variable                | Default             | Notes                                                                   |
| ----------------------- | ------------------- | ----------------------------------------------------------------------- |
| `APP_ENV`               | `development`       | `development` or `production`                                           |
| `APP_HOST`              | `127.0.0.1`         | Must be an IP address                                                   |
| `APP_PORT`              | `8080`              | Valid non-zero TCP port                                                 |
| `APP_TIMEZONE`          | `Asia/Jakarta`      | Valid IANA timezone used for calendar-date defaults/display policy      |
| `DATABASE_URL`          | required            | `postgres://` or `postgresql://` connection URL                         |
| `SESSION_COOKIE_NAME`   | `flowly_session`    | Letters, digits, `_`, `-` only                                          |
| `SESSION_TTL_HOURS`     | `168`               | Positive integer                                                        |
| `SESSION_COOKIE_SECURE` | `false`             | Must be `true` when `APP_ENV=production` (HTTPS required)               |
| `FRONTEND_DIST_PATH`    | `../frontend/dist`  | Astro build output (used for production static serving, M9)             |
| `POSTGRES_USER`         | `flowly`            | Local Docker PostgreSQL only; keep in sync with `DATABASE_URL`          |
| `POSTGRES_PASSWORD`     | `change-me`         | Local Docker PostgreSQL only; keep in sync with `DATABASE_URL`          |
| `POSTGRES_DB`           | `flowly`            | Local Docker PostgreSQL only; keep in sync with `DATABASE_URL`          |

`BACKEND_URL` (default `http://127.0.0.1:8080`) is an optional Astro dev-server
variable for the `/api` proxy target. `RUST_LOG` optionally overrides the
backend tracing filter.

## Database and migrations

- Migrations live in `backend/migrations/` and are embedded with
  `sqlx::migrate!("./migrations")` as `flowly::MIGRATOR`.
- Pending migrations run automatically when the backend starts, before it
  begins listening. Migrations are forward-only; no down migrations are
  shipped.
- Local reset during development: `docker compose down -v` and start the
  database/backend again. In deployed environments, take a backup first and fix
  forward with a new migration.
- Schema tests in `backend/tests/database_schema.rs` create isolated temporary
  databases from `DATABASE_URL`, apply all migrations, and verify constraints,
  indexes, isolation, category uniqueness, invalid transaction shapes, and
  date stability. They clean up the temporary databases.

`0001_initial_schema.sql` creates:

- `users`, `workspaces`, `workspace_members`
- `accounts`, `categories`, `transactions`
- `sessions`

Key integrity rules enforced by the schema:

- UUID primary keys via `gen_random_uuid()`.
- Money as `BIGINT`: `accounts.opening_balance >= 0`,
  `transactions.amount > 0`; no floating-point monetary columns.
- Workspace isolation via composite unique keys `(workspace_id, id)` on
  `accounts` and `categories`, plus composite foreign keys from
  `transactions` so cross-workspace account/category references are rejected.
- Transaction type/field checks for `income`, `expense`, and `transfer`
  (including `from_account_id <> to_account_id`), plus a `BEFORE INSERT OR
  UPDATE` trigger requiring income/expense category types to match the
  transaction type.
- Active category names are case-insensitively unique per workspace and type
  via a partial unique index on `(workspace_id, type, lower(name)) WHERE
  is_active`; archived names remain reusable. Archived accounts and categories
  keep their historical references.
- `transactions.transaction_date` is PostgreSQL `DATE`; timestamps are
  `TIMESTAMPTZ` instants.
- `sessions.token_hash` is unique; only hashed session tokens are stored (raw
  tokens are never persisted).
- Indexes for workspace members, account/category filters, transaction date
  listings, transfer lookups, and session expiry.

## Timezone and date handling

- The default application timezone is `Asia/Jakarta`, configured through
  `APP_TIMEZONE` (validated IANA timezone; default when unset).
- Transaction dates are calendar dates stored as PostgreSQL `DATE` and exposed
  as `YYYY-MM-DD` strings. They carry no timezone and must not be shifted by
  UTC conversion:
  - Rust uses `chrono::NaiveDate` for transaction/calendar dates; date-range
    and "current month"/"today" defaults will be computed from the current
    instant in `APP_TIMEZONE`, not UTC.
  - PostgreSQL stores `transaction_date` as `DATE` and timestamps as
    `TIMESTAMPTZ` instants; business date defaults must not rely on SQL
    `CURRENT_DATE` under an unknown session timezone.
  - Astro treats API date strings as plain calendar dates and must not parse
    `YYYY-MM-DD` into UTC-shifted `Date` values for display or filtering.
- Dashboard and report date-range boundaries use inclusive
  `start_date`/`end_date` comparisons on `transaction_date`.
- The Phase 1 schema tests verify that a stored date such as `2026-12-31`
  remains exactly `2026-12-31` under `UTC`, `Asia/Jakarta`, and
  `America/New_York` database sessions.

Calendar-date defaulting for dashboard/report endpoints is implemented with
Phase 5; the timezone configuration and schema are already prepared for it.

## API conventions

Base path: `/api/v1`. JSON request/response bodies, server-side session cookies
from Phase 2, UUID identifiers, `YYYY-MM-DD` dates, integer IDR amounts.

Success:

```json
{ "success": true, "data": {}, "message": "Optional message" }
```

Error (no stack traces, SQL, secrets, or internal details):

```json
{
  "success": false,
  "error": {
    "code": "VALIDATION_ERROR",
    "message": "The request is invalid",
    "details": {}
  }
}
```

| HTTP status | Error code            | Use                                              |
| ----------- | --------------------- | ------------------------------------------------ |
| 400         | `BAD_REQUEST`         | Malformed request                                |
| 401         | `UNAUTHORIZED`        | Missing or invalid authentication                |
| 403         | `FORBIDDEN`           | Authenticated but not authorized                 |
| 404         | `NOT_FOUND`           | Missing resource or outside authorized scope     |
| 409         | `CONFLICT`            | Conflicts such as duplicate email / category name |
| 422         | `VALIDATION_ERROR`    | Valid JSON but business-rule validation failed   |
| 500         | `INTERNAL_ERROR`      | Unexpected server error                          |
| 503         | `SERVICE_UNAVAILABLE` | Dependency (database) unavailable                |

Implemented endpoint: `GET /api/v1/health` (checks database connectivity;
returns 503 with the error envelope if unreachable). Request bodies are capped
at 1 MiB.

## Future authentication and CSRF decisions (not implemented yet)

Phase 2 must implement these decisions; they are documented here and in the
implementation plan so they are not lost:

- Session cookies are `HttpOnly` and `SameSite=Lax`; `Secure` is required in
  production (already enforced by configuration validation).
- Unsafe methods (`POST`, `PATCH`, `PUT`, `DELETE`) validate the request
  `Origin` header against an explicitly configured trusted-origin allowlist.
- The Astro development proxy is accounted for: the browser's origin is the
  Astro dev origin (for example `http://localhost:4321`), while the proxy
  forwards `/api` to the backend. Production origins are configured explicitly
  for the deployed hostname/strategy. No wildcard origin is used.
- Session tokens are never exposed to frontend JavaScript or stored in
  `localStorage`/`sessionStorage`; the raw token exists only in the cookie.
- Only a cryptographic hash of each session token is stored in
  `sessions.token_hash` (unique); the raw token is never stored in the
  database.
- Passwords use Argon2id hashing, and session tokens come from a
  cryptographically secure random generator.

`TRUSTED_ORIGINS` / auth middleware are not implemented in Phase 1.

## Deployment preparation (homelab)

Nothing has been deployed to the Ubuntu Server. This phase only prepares the
architecture; see [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md) for the runbook
and remaining prerequisites.

- **Development:** root `.env`, local `docker-compose.yml` PostgreSQL, local
  `cargo run` backend, local Astro dev server with the `/api` proxy.
- **Production:** `.env.production` on the server (ignored by Git, created from
  `.env.production.example`), `docker-compose.prod.yml`, PostgreSQL container
  with the persistent `flowly_pgdata_prod` volume, and one application image
  built by `backend/Dockerfile` from the repository root. That image compiles
  the Axum backend and the static Astro build (`npm run build`), because Axum
  serves both `/api/v1/*` and the static frontend in production per the PRD.
- Production Compose keeps PostgreSQL internal (no published port), puts both
  services on an internal bridge network, uses health checks and
  `restart: unless-stopped`, and takes all configuration from environment
  variables. Secrets are never committed.
- **API routing strategy:** development keeps the Astro Vite `/api` proxy with
  `BACKEND_URL`; production uses same-origin relative `/api/v1` requests so no
  localhost or development IP is embedded in production code. The API routes
  are identical in both environments. If deployment later splits the static
  frontend from the API behind a reverse proxy, a configurable API base prefix
  will be documented then; no reverse proxy, TLS, DNS, Cloudflare Tunnel, or
  public port exposure is configured in this phase.
- **Migrations and backups:** SQLx migrations run on application startup; data
  migration and backup/restore use `pg_dump` and `pg_restore`. Never copy an
  active Docker volume directory as the primary migration or backup strategy.
  See `docs/DEPLOYMENT.md`.

## Commands

### Backend (`backend/`)

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test          # requires PostgreSQL running and DATABASE_URL configured
cargo run           # validates config, applies migrations, serves API
```

### Frontend (`frontend/`)

```sh
npm run dev
npm run build
npm run preview
```

When starting the Astro dev server in the background, use
`npx astro dev --background` and manage it with `npx astro dev status`,
`npx astro dev logs`, and `npx astro dev stop`.

### Database (repository root)

```sh
docker compose up -d db
docker compose ps
docker compose down       # keep data
docker compose down -v    # delete local data volume

# Validate future production configuration without starting anything:
docker compose -f docker-compose.prod.yml --env-file .env.production config
```

## Repository layout

Flowly uses a single root-level Git repository:

```text
flowly/
├── .git/
├── .dockerignore
├── .env.example
├── .env.production.example
├── .gitignore
├── PRD.md
├── README.md
├── docker-compose.yml
├── docker-compose.prod.yml
├── docs/
│   ├── DEPLOYMENT.md
│   └── IMPLEMENTATION_PLAN.md
├── backend/
│   ├── Dockerfile
│   ├── Cargo.toml
│   ├── migrations/
│   │   └── 0001_initial_schema.sql
│   ├── tests/
│   │   ├── database_schema.rs
│   │   └── health.rs
│   └── src/
│       ├── main.rs            # startup, DB pool, migrations, listener
│       ├── lib.rs             # exposes modules and MIGRATOR
│       ├── config/mod.rs      # validated environment config
│       ├── state.rs           # AppState { db, config }
│       ├── response.rs        # success envelope
│       ├── errors/mod.rs      # AppError -> error envelope
│       ├── handlers/health.rs
│       └── routes/mod.rs      # /api/v1 router, body limit, tracing
└── frontend/
    ├── astro.config.mjs       # static output + /api dev proxy
    └── src/                   # starter UI; Flowly pages arrive in Phase 6
```

The former nested `backend/.git` and `frontend/.git` directories are preserved
inside the root `.git/preserved/` archive rather than deleted; the existing
Astro initial commit is retained in the monorepo history.
