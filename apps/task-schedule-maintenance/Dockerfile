# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite maintenance scheduler (apps/task-schedule-maintenance).
#
#   docker build -f apps/task-schedule-maintenance/Dockerfile -t appwrite/appwrite:dev-task-schedule-maintenance .
#
# The build context is filtered by apps/task-schedule-maintenance/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/task-schedule-maintenance ./apps/task-schedule-maintenance

# Unset, apps/task-schedule-maintenance/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/task-schedule-maintenance/target \
    cargo build --release --locked --manifest-path apps/task-schedule-maintenance/Cargo.toml \
    && cp apps/task-schedule-maintenance/target/release/task-schedule-maintenance /usr/local/bin/task-schedule-maintenance

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/task-schedule-maintenance /usr/local/bin/task-schedule-maintenance

ENTRYPOINT ["/usr/local/bin/task-schedule-maintenance"]
