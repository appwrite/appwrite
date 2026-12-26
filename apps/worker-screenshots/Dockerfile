# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183
#
# Appwrite screenshots queue worker (apps/worker-screenshots).
#
#   docker build -f apps/worker-screenshots/Dockerfile -t appwrite/appwrite:dev-worker-screenshots .
#
# The build context is filtered by apps/worker-screenshots/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-screenshots ./apps/worker-screenshots

# Unset, apps/worker-screenshots/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-screenshots/target \
    cargo build --release --locked --manifest-path apps/worker-screenshots/Cargo.toml \
    && cp apps/worker-screenshots/target/release/worker-screenshots /usr/local/bin/worker-screenshots

# Self-hosted CE writes local screenshots into the shared appwrite-uploads volume
# created by appwrite (root:root 0755); object-storage deployments can still set runAsNonRoot.
FROM gcr.io/distroless/static-debian12 AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-screenshots /usr/local/bin/worker-screenshots

ENTRYPOINT ["/usr/local/bin/worker-screenshots"]
