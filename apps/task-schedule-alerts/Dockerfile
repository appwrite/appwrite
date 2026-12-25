# syntax=docker/dockerfile:1.7
#
# Appwrite schedule-alerts scheduler task (apps/task-schedule-alerts).
#
#   docker build -f apps/task-schedule-alerts/Dockerfile -t appwrite/appwrite:dev-task-schedule-alerts .
#
# The build context is filtered by apps/task-schedule-alerts/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# This app, and the other apps' manifests: Cargo loads every workspace member.
COPY apps ./apps

# In place of the root release profile's fat LTO, which suits the API. CI turns LTO off on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO=thin
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/target \
    cargo build --release --locked -p task-schedule-alerts \
    && cp target/release/task-schedule-alerts /usr/local/bin/task-schedule-alerts

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/task-schedule-alerts /usr/local/bin/task-schedule-alerts

ENTRYPOINT ["/usr/local/bin/task-schedule-alerts"]
