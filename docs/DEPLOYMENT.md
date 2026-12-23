# Flowly Deployment Preparation

This document prepares Flowly for a future self-hosted production deployment on
an Ubuntu Server homelab. **No deployment has been performed.** The Ubuntu
Server's IP address, domain, resources, and exposure method are intentionally
not assumed, and no reverse proxy, TLS, DNS, Cloudflare Tunnel, or public
network exposure is configured.

The application is still under development: authentication, product APIs,
frontend pages, and production static serving are implemented in later phases.
The files below prepare the architecture now so those phases can be deployed
without changing the development workflow.

## 1. Development and production separation

| Concern            | Development                                             | Future production                                                          |
| ------------------ | ------------------------------------------------------- | -------------------------------------------------------------------------- |
| Compose file       | `docker-compose.yml`                                    | `docker-compose.prod.yml`                                                  |
| Environment file   | `.env` (ignored) from `.env.example`                    | `.env.production` (ignored) from `.env.production.example`                 |
| Backend            | `cd backend && cargo run` on `127.0.0.1:8080`           | Container built from `backend/Dockerfile`, internal port `8080`             |
| Frontend           | Astro dev server on `localhost:4321`, `/api` proxy      | Static `npm run build` output inside the application image, served by Axum |
| Database           | `docker compose up -d db`, local port `127.0.0.1:5432`  | Internal `db` service, no published port, persistent `flowly_pgdata_prod`   |
| API routing        | Astro Vite proxy -> `BACKEND_URL` (default `127.0.0.1`) | Same-origin relative `/api/v1` requests; no dev host/IP in production code |
| Configuration      | `.env` with development values                          | Server-side `.env.production` with production secrets                      |
| Application schema | Same SQLx migrations                                    | Same SQLx migrations applied automatically at startup                      |

`backend/Dockerfile` is a multi-stage build from the repository root. It builds
the Astro static frontend (`frontend/`) and the Rust + Axum backend
(`backend/`), then produces a minimal Debian runtime image containing the
backend binary, embedded migrations, and `frontend/dist`. This matches the planned
architecture: one Axum application serves `/api/v1/*` and the static frontend
in production. `docker-compose.prod.yml` runs two services, `db` and `app`, on
an internal Docker network:

- `db` is not published to the host; only `app` can reach it on the internal
  network.
- `app` publishes to `127.0.0.1` by default using `APP_PUBLISH_ADDRESS` and
  `APP_PUBLISH_PORT`. Keep loopback binding until a reverse proxy/TLS/exposure
  decision is made on the server.
- Both services use `restart: unless-stopped`.
- Both services have health checks (`pg_isready` for PostgreSQL, and
  `GET /api/v1/health` for the application).
- PostgreSQL data persists in the named volume `flowly_pgdata_prod`.

## 2. Frontend/backend API routing

- **Development:** the Astro dev server proxies `/api` to `BACKEND_URL`
  (default `http://127.0.0.1:8080`). This stays unchanged.
- **Production:** the static Astro output calls the API with same-origin
  relative paths (`/api/v1/...`), served by Axum. No localhost address or
  development IP is compiled into production code.
- **Split deployment later:** if the static frontend and API are separated
  behind a reverse proxy in a future deployment, configure an explicit
  API base URL/prefix at build time (documented when that strategy is chosen).
  API route paths remain identical across environments.

No reverse proxy, TLS certificate, domain, DNS, or public exposure is configured
now; those remain deployment prerequisites.

## 3. Server prerequisites (future)

On the Ubuntu Server, the deployment method and resources are for the product
owner to choose. At minimum, the host will need:

- Docker Engine with the Docker Compose plugin.
- A checkout/transfer method for the repository and secure transfer for backup
  files (method not prescribed here).
- A server-side `.env.production` file created from `.env.production.example`,
  with strong, unique secrets and appropriate file permissions (for example
  `chmod 600 .env.production`). Never commit this file.
- A decision on how the app will be exposed (reverse proxy, TLS, domain/DNS)
  before changing `APP_PUBLISH_ADDRESS` or publishing ports beyond loopback.
- A backup destination outside the Docker host/volume and a retention policy.

## 4. Building and running production Compose

From the repository root on the server (once prerequisites are decided):

```sh
# Validate the rendered configuration with the production env file:
docker compose -f docker-compose.prod.yml --env-file .env.production config

# Build the application image and start the stack:
docker compose -f docker-compose.prod.yml --env-file .env.production up -d --build

# Check health and logs:
docker compose -f docker-compose.prod.yml --env-file .env.production ps
docker compose -f docker-compose.prod.yml --env-file .env.production logs -f app
```

On first startup the application applies pending SQLx migrations before it
begins listening. Verify from the host (with the default loopback binding):

```sh
curl http://127.0.0.1:8080/api/v1/health
```

Stop without deleting data (the named volume persists):

```sh
docker compose -f docker-compose.prod.yml --env-file .env.production stop
```

**Never run `docker compose -f docker-compose.prod.yml ... down -v` on the
server** unless you explicitly intend to delete the production database volume
and have a verified backup.

For updates: back up the database first (section 6), pull/copy the new code,
run `up -d --build`, and check the health endpoint and logs. Migrations are
forward-only; fix forward with a new migration if a release has a schema issue.

## 5. Database migrations

- Migrations are checked into `backend/migrations/` and embedded at compile
  time with `sqlx::migrate!("./migrations")`.
- They are applied automatically on backend startup; they are not applied by
  copying data or copying a Docker volume.
- SQLx records applied migrations in `_sqlx_migrations`. Migrations are
  forward-only; there are no automatic down migrations.
- Both local development and production run the exact same migration files and
  schema.

### Migrating from local development to the server

Use a logical PostgreSQL dump/restore rather than copying a Docker volume
directory while PostgreSQL is running.

1. Export the local development database in custom format:

   ```sh
   docker compose exec -T db sh -c \
     'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc --no-owner --no-acl' \
     > flowly-local-$(date +%Y%m%d).dump
   ```

2. Transfer the dump file to the server through your chosen secure method. Do
   not commit the dump to Git.

3. On a fresh server, start only the database service with a new empty volume:

   ```sh
   docker compose -f docker-compose.prod.yml --env-file .env.production up -d db
   docker compose -f docker-compose.prod.yml --env-file .env.production ps
   ```

4. Restore the dump into the empty database. A full restore includes both the
   schema and the `_sqlx_migrations` rows, so the application sees the migration
   state as already applied:

   ```sh
   docker compose -f docker-compose.prod.yml --env-file .env.production exec -T db \
     sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --no-owner --no-acl --exit-on-error' \
     < flowly-local-YYYYMMDD.dump
   ```

   For an existing production database that already has data, stop `app`, take
   a backup first, and restore only into a clean/recreated database (or use an
   explicitly reviewed data-only restore). Do not restore over live data
   without a verified backup.

5. Start the application and verify:

   ```sh
   docker compose -f docker-compose.prod.yml --env-file .env.production up -d app
   curl http://127.0.0.1:8080/api/v1/health
   docker compose -f docker-compose.prod.yml --env-file .env.production exec db \
     psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -c \
     'SELECT version, description, success FROM _sqlx_migrations;'
   ```

If a production database is restored without `_sqlx_migrations` (for example a
data-only load into a freshly migrated schema), the migration table and schema
must already match the code version before starting the application.

## 6. Database backup and restore

PostgreSQL data persists across container restarts, recreations, and updates
through the named volume `flowly_pgdata_prod`. That protects against container
restarts; it is not a backup. Take regular logical backups off the host.

### Backup with `pg_dump`

```sh
docker compose -f docker-compose.prod.yml --env-file .env.production exec -T db \
  sh -c 'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc --no-owner --no-acl' \
  > flowly-backup-$(date +%Y%m%d-%H%M%S).dump
```

- Copy the resulting `.dump` file to storage outside the Docker host/volume and
  apply appropriate permissions and retention.
- Schedule backups according to the chosen homelab policy; test restores
  periodically.
- Never rely on copying an active Docker volume directory (for example
  `/var/lib/docker/volumes/...`) as the primary backup or migration strategy.

### Restore with `pg_restore`

For a full restore, restore into a fresh/empty database (a new volume or a
recreated database after taking a safety backup) while the application is
stopped:

```sh
docker compose -f docker-compose.prod.yml --env-file .env.production stop app
docker compose -f docker-compose.prod.yml --env-file .env.production exec -T db \
  sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --no-owner --no-acl --exit-on-error' \
  < flowly-backup-YYYYMMDD-HHMMSS.dump
docker compose -f docker-compose.prod.yml --env-file .env.production up -d app
```

If restoring over an existing database with `--clean --if-exists`, confirm the
backup first and understand that existing objects/data will be replaced.
Restoring transfers/SQLx metadata including `_sqlx_migrations` keeps the schema
and migration history consistent with the dump. After restoring, check the
health endpoint and application logs.

## 7. Remaining deployment prerequisites

These are intentionally not decided or configured in Phase 1:

- Finish product phases (authentication, accounts/categories/transactions,
  dashboard/reports, frontend, production static serving).
- Decide reverse proxy/TLS/domain/DNS/public access strategy on the Ubuntu
  Server; keep PostgreSQL unpublished.
- Choose actual server resources, storage, deployment/update method, and
  secrets management; create `.env.production` on the server.
- Choose backup schedule, off-host storage, retention, and run a restore drill.
- Decide monitoring/log rotation and any host firewall policy.
- Run the first real deployment only after the product phases and these
  decisions are approved.
