# Production image for Flowly: Rust + Axum API and the static Astro build
# served by Axum. Build from the repository root:
#   docker build -f backend/Dockerfile -t flowly .

# syntax=docker/dockerfile:1

FROM node:24-alpine AS frontend-build
WORKDIR /build/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

FROM rust:1-bookworm AS backend-build
WORKDIR /build/backend
COPY backend/ ./
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 flowly \
    && useradd --system --uid 10001 --gid flowly --home-dir /nonexistent --shell /usr/sbin/nologin flowly

LABEL org.opencontainers.image.source="https://github.com/reza0x5/flowly" \
      org.opencontainers.image.licenses="AGPL-3.0-only"

WORKDIR /app
COPY --from=backend-build /build/backend/target/release/flowly /app/flowly
COPY --from=frontend-build /build/frontend/dist /app/frontend/dist

ENV APP_ENV=production \
    APP_HOST=0.0.0.0 \
    APP_PORT=8080 \
    FRONTEND_DIST_PATH=/app/frontend/dist

EXPOSE 8080
USER flowly
CMD ["/app/flowly"]
