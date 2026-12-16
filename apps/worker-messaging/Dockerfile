# syntax=docker/dockerfile:1.7
#
# Appwrite messaging queue worker (apps/worker-messaging).
#
#   docker build -f apps/worker-messaging/Dockerfile -t appwrite/appwrite:dev-worker-messaging .
#
# The build context is filtered by apps/worker-messaging/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/locale/templates ./app/config/locale/templates
COPY apps/worker-messaging ./apps/worker-messaging

# Unset, apps/worker-messaging/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-messaging/target \
    cargo build --release --locked --manifest-path apps/worker-messaging/Cargo.toml \
    && cp apps/worker-messaging/target/release/worker-messaging /usr/local/bin/worker-messaging

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-messaging /usr/local/bin/worker-messaging

ENTRYPOINT ["/usr/local/bin/worker-messaging"]
