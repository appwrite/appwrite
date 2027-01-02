# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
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
COPY apps/task-schedule-alerts ./apps/task-schedule-alerts

# Unset, apps/task-schedule-alerts/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/task-schedule-alerts/target \
    cargo build --release --locked --manifest-path apps/task-schedule-alerts/Cargo.toml \
    && cp apps/task-schedule-alerts/target/release/task-schedule-alerts /usr/local/bin/task-schedule-alerts

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/task-schedule-alerts /usr/local/bin/task-schedule-alerts

ENTRYPOINT ["/usr/local/bin/task-schedule-alerts"]
