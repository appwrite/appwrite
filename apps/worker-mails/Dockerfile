# syntax=docker/dockerfile:1.7
#
# Appwrite mails queue worker (apps/worker-mails).
#
#   docker build -f apps/worker-mails/Dockerfile -t appwrite/appwrite:dev-worker-mails .
#
# The build context is filtered by apps/worker-mails/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/locale/templates ./app/config/locale/templates
# This app, and the other apps' manifests: Cargo loads every workspace member.
COPY apps ./apps

# In place of the root release profile's fat LTO, which suits the API. CI turns LTO off on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO=thin
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/target \
    cargo build --release --locked -p worker-mails \
    && cp target/release/worker-mails /usr/local/bin/worker-mails

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-mails /usr/local/bin/worker-mails

ENTRYPOINT ["/usr/local/bin/worker-mails"]
