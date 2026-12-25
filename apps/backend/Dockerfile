# Multi-stage Dockerfile for Kerso Tandhok backend (Laravel for Rust 0.4)
# Build on Windows/x86_64 for ARM64 Debian STB:
#   docker buildx build --platform linux/arm64 -t kerso-tandhok-backend:arm64 --output type=docker,dest=kerso-tandhok-backend-arm64.tar .

FROM --platform=$BUILDPLATFORM rust:1-bookworm AS builder

ARG BUILDARCH
ARG TARGETARCH

WORKDIR /build

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev ca-certificates cmake \
    && if [ "$TARGETARCH" = "arm64" ] && [ "$BUILDARCH" != "arm64" ]; then \
        apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu g++-aarch64-linux-gnu libc6-dev-arm64-cross \
        && rustup target add aarch64-unknown-linux-gnu; \
    fi \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
COPY database ./database

RUN if [ "$TARGETARCH" = "arm64" ] && [ "$BUILDARCH" != "arm64" ]; then \
        export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
               CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
               CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
               AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar; \
        cargo build --release --bin backend --target aarch64-unknown-linux-gnu \
        && aarch64-linux-gnu-strip /build/target/aarch64-unknown-linux-gnu/release/backend \
        && cp /build/target/aarch64-unknown-linux-gnu/release/backend /build/backend; \
    else \
        cargo build --release --bin backend \
        && strip /build/target/release/backend \
        && cp /build/target/release/backend /build/backend; \
    fi

FROM debian:bookworm-slim AS runtime

WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 curl tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 10001 app

COPY --from=builder /build/backend /app/backend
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
