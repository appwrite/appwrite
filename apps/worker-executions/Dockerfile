# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
#
# Appwrite executions queue worker (apps/worker-executions).
#
#   docker build -f apps/worker-executions/Dockerfile -t appwrite/appwrite:dev-worker-executions .
#
# The build context is filtered by apps/worker-executions/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-executions ./apps/worker-executions

# Unset, apps/worker-executions/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-executions/target \
    cargo build --release --locked --manifest-path apps/worker-executions/Cargo.toml \
    && cp apps/worker-executions/target/release/worker-executions /usr/local/bin/worker-executions

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-executions /usr/local/bin/worker-executions

ENTRYPOINT ["/usr/local/bin/worker-executions"]
