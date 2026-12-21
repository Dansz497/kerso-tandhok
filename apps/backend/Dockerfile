# Multi-stage Dockerfile for Kerso Tandhok backend (Laravel for Rust 0.4)
# Build on Windows/x86_64 for ARM64 Debian STB:
#   docker buildx build --platform linux/arm64 -t kerso-tandhok-backend:arm64 --output type=docker,dest=kerso-tandhok-backend-arm64.tar .

FROM rust:1-bookworm AS builder

WORKDIR /build

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY database ./database

RUN cargo build --release --bin backend \
    && strip /build/target/release/backend

FROM debian:bookworm-slim AS runtime

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 curl tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 10001 app

COPY --from=builder /build/target/release/backend /app/backend
COPY public /app/public
COPY resources/views /app/resources/views

RUN mkdir -p /app/storage/app/private /app/storage/app/public /app/storage/framework/sessions /app/storage/logs \
    && chown -R app:app /app

USER app

ENV APP_BASE_PATH=/app \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    TZ=Asia/Jakarta

EXPOSE 8000 8080

CMD ["/app/backend"]
