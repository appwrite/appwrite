# syntax=docker/dockerfile:1.7
#
# Appwrite webhooks queue worker (apps/worker-webhooks).
#
#   docker build -f apps/worker-webhooks/Dockerfile -t appwrite/appwrite:dev-worker-webhooks .
#
# The build context is filtered by apps/worker-webhooks/Dockerfile.dockerignore.

# The base image's Rust. rust-toolchain.toml decides the compiler: the builder installs its
# channel when the two differ, so keeping this in step only saves that download.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

# The compiler CI and every other build of the workspace use.
COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/locale/templates/email-webhook-failed.tpl ./app/config/locale/templates/email-webhook-failed.tpl
COPY apps/worker-webhooks ./apps/worker-webhooks

# Unset, apps/worker-webhooks/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-webhooks/target \
    cargo build --release --locked --manifest-path apps/worker-webhooks/Cargo.toml \
    && cp apps/worker-webhooks/target/release/worker-webhooks /usr/local/bin/worker-webhooks

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-webhooks /usr/local/bin/worker-webhooks

ENTRYPOINT ["/usr/local/bin/worker-webhooks"]
