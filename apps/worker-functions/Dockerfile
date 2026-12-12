# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite functions queue worker (apps/worker-functions).
#
#   docker build -f apps/worker-functions/Dockerfile -t appwrite/appwrite:dev-worker-functions .
#
# The build context is filtered by apps/worker-functions/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-functions ./apps/worker-functions

# Unset, apps/worker-functions/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-functions/target \
    cargo build --release --locked --manifest-path apps/worker-functions/Cargo.toml \
    && cp apps/worker-functions/target/release/worker-functions /usr/local/bin/worker-functions

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-functions /usr/local/bin/worker-functions

ENTRYPOINT ["/usr/local/bin/worker-functions"]
