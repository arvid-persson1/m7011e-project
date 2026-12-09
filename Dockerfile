FROM lukemathwalker/cargo-chef:0.1.78-rust-1.100-slim-bookworm AS base
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
        pkg-config \
        libssl-dev \
        ca-certificates \
    && rm -rf /var/lib/apt/lists/*

FROM base AS planner
COPY . .
RUN cargo chef prepare

FROM base AS builder
COPY --from=planner /app/recipe.json recipe.json
ARG SERVICE
ENV SQLX_OFFLINE=true
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo chef cook --release --bin ${SERVICE}
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --locked --release --bin ${SERVICE} && \
    cp target/release/${SERVICE} /service

FROM gcr.io/distroless/cc-debian12:nonroot AS runtime
LABEL org.opencontainers.image.source=https://github.com/arvid-persson1/m7011e-project
COPY --from=builder /usr/lib/x86_64-linux-gnu/libssl.so.3    /usr/lib/x86_64-linux-gnu/libssl.so.3
COPY --from=builder /usr/lib/x86_64-linux-gnu/libcrypto.so.3 /usr/lib/x86_64-linux-gnu/libcrypto.so.3
COPY --from=builder /etc/ssl/certs/ca-certificates.crt       /etc/ssl/certs/ca-certificates.crt
EXPOSE 8000
ENV ROCKET_ADDRESS=0.0.0.0 \
    ROCKET_PORT=8000 \
    ROCKET_LOG_LEVEL=normal \
    ROCKET_CLI_COLORS=false
WORKDIR /app
COPY --from=builder --chmod=500 --chown=65532:65532 /service /app/service
ENTRYPOINT ["/app/service"]
