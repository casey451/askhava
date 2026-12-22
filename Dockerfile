# Production image for Ask Hava: one image, two commands (web and worker).
# SEC-021, SEC-045: every base image is pinned by digest; Dependabot's `docker`
# ecosystem proposes new digests. There is deliberately no `# syntax=` line
# (it would pull another image, D-491). Web: `askhava-server` (the default).
# Worker: start the same image with the entrypoint `worker`. Never enable
# `test-control` here (SEC-035). Running the worker needs the entrypoint override.
# The `browser` stage compiles the small browser scripts (`app/<crate>/static/*.ts`, `tsc --strict`
# through `npm run build`, D-453) and the runtime keeps only the `.js`, under
# /srv/askhava/static/<crate>/, the `/static/<crate>/` paths the templates load (T173, D-1281).
# Node, npm and node_modules never reach the runtime image.

FROM node:22.23.4-trixie-slim@sha256:2117f713a417f3aff682ac8f5bc2ebbdf1beed51f36e67ab1e0fd3866b6d2d8f AS browser
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --ignore-scripts --no-audit --no-fund
COPY app ./app
RUN npm run build \
    && for js in app/*/static/*.js; do \
         crate="${js#app/}"; crate="${crate%%/*}"; \
         mkdir -p "/out/static/${crate}" && cp "$js" "/out/static/${crate}/"; \
       done \
    && test -n "$(ls -A /out/static)"

FROM rust:1.100.1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS chef
# rustup would otherwise fetch clippy and rustfmt for rust-toolchain.toml.
ENV RUSTUP_TOOLCHAIN=1.100.1
RUN cargo install cargo-chef --locked --version 0.1.78
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
# SQLx must never reach for a database during the build (offline query data).
ENV SQLX_OFFLINE=true
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json -p askhava-server
COPY . .
RUN cargo build --release --locked -p askhava-server --bins \
    && cp target/release/server /usr/local/bin/askhava-server \
    && cp target/release/worker /usr/local/bin/worker

# PostgreSQL 16's client tools (pg_dump, pg_restore, psql) for the nightly export (T109, OPS-013,
# OPS-051, D-3155, D-4708): Debian trixie ships only 17, so they come from the PostgreSQL apt
# repository, whose signing key is fetched here and refused unless its fingerprint is the pinned one;
# curl and gnupg stay in this stage and never reach the runtime image.
FROM debian:trixie-slim@sha256:a72b4433de1cf7d6bae0c4cee74d0547f58601a643b3375f070c51600d63b6b2 AS pgdg
ARG PGDG_FINGERPRINT=B97B0AFCAA1A47F044F244A07FCC7D46ACCC4CF8
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl gnupg \
    && curl -fsSL -o /tmp/pgdg.asc https://www.postgresql.org/media/keys/ACCC4CF8.asc \
    && test "$(gpg --show-keys --with-colons /tmp/pgdg.asc | awk -F: '$1 == "fpr" {print $10}')" = "${PGDG_FINGERPRINT}" \
    && gpg --dearmor -o /pgdg.gpg /tmp/pgdg.asc

FROM debian:trixie-slim@sha256:a72b4433de1cf7d6bae0c4cee74d0547f58601a643b3375f070c51600d63b6b2 AS runtime
COPY --from=pgdg /pgdg.gpg /usr/share/keyrings/pgdg.gpg
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3t64 \
    && echo "deb [signed-by=/usr/share/keyrings/pgdg.gpg] https://apt.postgresql.org/pub/repos/apt trixie-pgdg main" \
         > /etc/apt/sources.list.d/pgdg.list \
    && apt-get update \
    && apt-get install -y --no-install-recommends postgresql-client-16 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin askhava
# The export's path helper takes the first PostgreSQL 16 binary on PATH (D-4708); /usr/bin/pg_dump is
# Debian's pg_wrapper, so PostgreSQL 16's own folder comes first.
ENV PATH="/usr/lib/postgresql/16/bin:${PATH}"
COPY --from=builder /usr/local/bin/askhava-server /usr/local/bin/askhava-server
COPY --from=builder /usr/local/bin/worker /usr/local/bin/worker
COPY --from=browser /out/static /srv/askhava/static
USER 10001
ENTRYPOINT ["askhava-server"]
