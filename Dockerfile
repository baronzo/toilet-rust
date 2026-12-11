# Build stage: the full Rust image already has the C toolchain (bundled SQLite) and OpenSSL headers.
FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

# Run stage
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=build /app/target/release/toilet-tracker /app/toilet-tracker
# Public CA certificate of the Supabase database (not a secret).
COPY certs/supabase-ca.crt /app/certs/supabase-ca.crt
ENV DATABASE_CA_CERT=/app/certs/supabase-ca.crt
# The host provides PORT. DATABASE_URL and API_KEY must be set as secrets on the host.
CMD ["/app/toilet-tracker"]
