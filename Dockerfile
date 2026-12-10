# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder
WORKDIR /src

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p intouch-relay

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /var/lib/intouch intouch \
    && mkdir -p /data \
    && chown intouch:intouch /data

COPY --from=builder /src/target/release/intouch-relay /usr/local/bin/intouch-relay

USER intouch
ENV INTOUCH_RELAY_ADDR=0.0.0.0:8788 \
    INTOUCH_RELAY_DB=/data/intouch-relay.db \
    RUST_LOG=intouch_relay=info,tower_http=info
VOLUME ["/data"]
EXPOSE 8788
ENTRYPOINT ["intouch-relay"]
