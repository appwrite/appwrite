# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
#
# Appwrite schedule-functions scheduler task (apps/task-schedule-functions).
#
#   docker build -f apps/task-schedule-functions/Dockerfile -t appwrite/appwrite:dev-task-schedule-functions .
#
# The build context is filtered by apps/task-schedule-functions/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/task-schedule-functions ./apps/task-schedule-functions

# Unset, apps/task-schedule-functions/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/task-schedule-functions/target \
    cargo build --release --locked --manifest-path apps/task-schedule-functions/Cargo.toml \
    && cp apps/task-schedule-functions/target/release/task-schedule-functions /usr/local/bin/task-schedule-functions

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/task-schedule-functions /usr/local/bin/task-schedule-functions

ENTRYPOINT ["/usr/local/bin/task-schedule-functions"]
