# Flowly

Flowly is a personal and small-business cash-flow management web application.
It keeps Personal and Business financial contexts separate, records income,
expenses, and transfers, and derives account balances and reports from
transaction history.

- Product contract and full requirements: [`PRD.md`](PRD.md)
- Implementation plan, decisions, and remaining phases:
  [`docs/IMPLEMENTATION_PLAN.md`](docs/IMPLEMENTATION_PLAN.md)

**Current status:** Phase 0 (project foundation / PRD milestone M1) is
implemented and verified. Database schema, authentication, financial features,
and the product UI are not implemented yet.

## Stack

| Layer    | Technology                                              |
| -------- | ------------------------------------------------------- |
| Backend  | Rust (edition 2024), Axum, Tokio, SQLx, PostgreSQL      |
| Frontend | Astro (static output), HTML, CSS, lightweight JS        |
| Database | PostgreSQL 17 (local Docker container), UUID keys       |
| Money    | Integer IDR stored as `BIGINT` / Rust `i64`             |

## Prerequisites

Verified with the versions below; newer compatible versions are fine.

- Rust 1.100.1 and Cargo (`rustc --version`)
- Node.js 24.17.0 and npm 11.13.0 (Astro requires Node `>=22.23.4`)
- Docker 29.10.2 with Docker Compose v5.8.1
- `curl` for quick API checks

No system PostgreSQL client is required; PostgreSQL runs in Docker.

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

   The backend loads `.env` from the repository root (or process environment)
   and validates all configuration before listening. Check it:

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
data).

## Configuration

All variables are read from the process environment, falling back to `.env`.
Placeholders are in [`.env.example`](.env.example). Startup fails with a clear
error (never echoing secret values) if configuration is invalid.

| Variable                | Default               | Notes                                                        |
| ----------------------- | --------------------- | ------------------------------------------------------------ |
| `APP_ENV`               | `development`         | `development` or `production`                                |
| `APP_HOST`              | `127.0.0.1`           | Must be an IP address                                        |
| `APP_PORT`              | `8080`                | Valid non-zero TCP port                                      |
| `DATABASE_URL`          | required              | `postgres://` or `postgresql://` connection URL              |
| `SESSION_COOKIE_NAME`   | `flowly_session`      | Letters, digits, `_`, `-` only                               |
| `SESSION_TTL_HOURS`     | `168`                 | Positive integer                                             |
| `SESSION_COOKIE_SECURE` | `false`               | Must be `true` when `APP_ENV=production` (HTTPS required)    |
| `FRONTEND_DIST_PATH`    | `../frontend/dist`    | Astro build output (used for production static serving, M9)  |
| `POSTGRES_USER`         | `flowly`              | Local Docker PostgreSQL only; keep in sync with `DATABASE_URL` |
| `POSTGRES_PASSWORD`     | `change-me`           | Local Docker PostgreSQL only; keep in sync with `DATABASE_URL` |
| `POSTGRES_DB`           | `flowly`              | Local Docker PostgreSQL only; keep in sync with `DATABASE_URL` |

`BACKEND_URL` (default `http://127.0.0.1:8080`) is an optional Astro dev-server
variable for the `/api` proxy target. `RUST_LOG` optionally overrides the
backend tracing filter.

## Commands

### Backend (`backend/`)

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test          # requires PostgreSQL running and DATABASE_URL configured
cargo run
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
```

Migrations are forward-only SQL files in `backend/migrations/` (added in
Phase 1 / M2). Local reset strategy during development is `docker compose down
-v` and re-apply; production rollback strategy is documented in the plan.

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

## Repository layout

```text
flowly/
├── PRD.md
├── README.md
├── docker-compose.yml
├── .env.example
├── docs/IMPLEMENTATION_PLAN.md
├── backend/
│   ├── Cargo.toml
│   ├── migrations/            # Phase 1
│   ├── tests/health.rs
│   └── src/
│       ├── main.rs            # startup, DB pool, listener
│       ├── lib.rs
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

`backend/` and `frontend/` each contain their own Git repository; the project
root is not currently a Git repository.
