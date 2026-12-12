# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite webhooks queue worker (apps/worker-webhooks).
#
#   docker build -f apps/worker-webhooks/Dockerfile -t appwrite/appwrite:dev-worker-webhooks .
#
# The build context is filtered by apps/worker-webhooks/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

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

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-webhooks /usr/local/bin/worker-webhooks

ENTRYPOINT ["/usr/local/bin/worker-webhooks"]
