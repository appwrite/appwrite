# syntax=docker/dockerfile:1.7
#
# Appwrite stats-usage queue worker (apps/worker-stats-usage).
#
#   docker build -f apps/worker-stats-usage/Dockerfile -t appwrite/appwrite:dev-worker-stats-usage .
#
# The build context is filtered by apps/worker-stats-usage/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-stats-usage ./apps/worker-stats-usage

# Unset, apps/worker-stats-usage/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-stats-usage/target \
    cargo build --release --locked --manifest-path apps/worker-stats-usage/Cargo.toml \
    && cp apps/worker-stats-usage/target/release/worker-stats-usage /usr/local/bin/worker-stats-usage

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-stats-usage /usr/local/bin/worker-stats-usage

ENTRYPOINT ["/usr/local/bin/worker-stats-usage"]
