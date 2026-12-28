FROM rust:slim-bookworm AS sources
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

FROM sources AS build
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    CRABBER_PREGENERATED=1 cargo build --locked --bin crabber && \
    cp target/debug/crabber /usr/local/bin/crabber

# Collect the exact test executable produced by Cargo, even with a warm target cache.
FROM sources AS series-build
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    CRABBER_PREGENERATED=1 cargo test --locked --bin crabber --no-run --message-format=json-render-diagnostics > /tmp/test-build && \
    cp "$(sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' /tmp/test-build)" /usr/local/bin/series-tests

FROM debian:bookworm-slim AS series-tests
COPY --from=series-build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=series-build /usr/local/bin/series-tests /usr/local/bin/series-tests
ENTRYPOINT ["/usr/local/bin/series-tests", "--ignored", "--exact", "usenet::tests::sabnzbd_lifecycle", "--nocapture"]

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && \
    apt-get clean && mkdir /data && chown 1000:1000 /data
COPY --from=build /usr/local/bin/crabber /usr/local/bin/crabber
USER 1000:1000
WORKDIR /data
ENTRYPOINT ["/usr/local/bin/crabber"]
