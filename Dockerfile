# --- frontend ---------------------------------------------------------------
FROM node:22-alpine AS web
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

# --- backend ----------------------------------------------------------------
FROM rust:1.99-bookworm AS api
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY src ./src
RUN cargo build --release --locked

# --- runtime ----------------------------------------------------------------
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=api /app/target/release/shiftgrid /usr/local/bin/shiftgrid
COPY --from=web /app/web/dist /app/web/dist
RUN mkdir -p /data
ENV PORT=8787 \
    WEB_DIR=/app/web/dist \
    DATABASE_PATH=/data/roster.db \
    DEMO_RESET=1 \
    RUST_LOG=shiftgrid=info
EXPOSE 8787
CMD ["shiftgrid"]
