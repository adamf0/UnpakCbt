# Multi-stage Rust build for UnpakCbt API
FROM rust:1.99-bookworm AS builder

WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY crates ./crates

RUN cargo build --release --bin unpak_cbt_api

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 1000 app \
    && useradd --uid 1000 --gid 1000 --create-home --shell /usr/sbin/nologin app

WORKDIR /app
COPY --from=builder /app/target/release/unpak_cbt_api /app/unpak_cbt_api
RUN mkdir -p /app/wwwroot/uploads/pertanyaan_img /app/wwwroot/uploads/jawaban_img \
    && chown -R app:app /app

USER app
EXPOSE 8080
ENV PORT=8080
ENV APP_TIMEZONE=Asia/Jakarta
ENV UPLOADS_ROOT=/app/wwwroot/uploads

ENTRYPOINT ["/app/unpak_cbt_api"]
