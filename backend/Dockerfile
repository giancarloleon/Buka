# Build multi-etapa: compila en una imagen con toolchain y ejecuta en una
# imagen mínima sin compilador, como usuario sin privilegios.
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock clippy.toml rustfmt.toml ./
COPY crates ./crates
COPY migrations ./migrations
RUN cargo build --release --locked --bin api

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 app
COPY --from=builder /app/target/release/api /usr/local/bin/api
USER app
EXPOSE 8080
CMD ["api"]
