FROM rust:slim-bookworm AS build
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends cmake g++ make perl

# Reuse the host's Buf plugins. task dev:up generates these before the build.
ENV CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2 SQLX_OFFLINE=true
COPY Cargo.toml Cargo.lock build.rs ./
COPY crates crates
COPY migrations migrations
COPY .sqlx .sqlx
COPY generated generated
COPY src src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    CRABBER_PREGENERATED=1 cargo build --locked --bin crabber && \
    cp target/debug/crabber /usr/local/bin/crabber

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && \
    apt-get clean && mkdir /data && chown 1000:1000 /data
COPY --from=build /usr/local/bin/crabber /usr/local/bin/crabber
USER 1000:1000
WORKDIR /data
ENTRYPOINT ["/usr/local/bin/crabber"]
