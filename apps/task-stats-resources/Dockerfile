# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite stats-resources scheduler task (apps/task-stats-resources).
#
#   docker build -f apps/task-stats-resources/Dockerfile -t appwrite/appwrite:dev-task-stats-resources .
#
# The build context is filtered by apps/task-stats-resources/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/task-stats-resources ./apps/task-stats-resources

# Unset, apps/task-stats-resources/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/task-stats-resources/target \
    cargo build --release --locked --manifest-path apps/task-stats-resources/Cargo.toml \
    && cp apps/task-stats-resources/target/release/task-stats-resources /usr/local/bin/task-stats-resources

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/task-stats-resources /usr/local/bin/task-stats-resources

ENTRYPOINT ["/usr/local/bin/task-stats-resources"]
