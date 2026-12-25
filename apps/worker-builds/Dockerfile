# syntax=docker/dockerfile:1.7
#
# Appwrite builds queue worker (apps/worker-builds).
#
#   docker build -f apps/worker-builds/Dockerfile -t appwrite/appwrite:dev-worker-builds .
#
# The build context is filtered by apps/worker-builds/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/frameworks.json ./app/config/frameworks.json
COPY apps/worker-builds ./apps/worker-builds

# Unset, apps/worker-builds/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-builds/target \
    cargo build --release --locked --manifest-path apps/worker-builds/Cargo.toml \
    && cp apps/worker-builds/target/release/worker-builds /usr/local/bin/worker-builds

# Self-hosted CE writes source archives into the shared appwrite-builds volume created by appwrite
# (root:root 0755); object-storage deployments can still set runAsNonRoot.
FROM gcr.io/distroless/static-debian12 AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

# Read at startup when _APP_COMPUTE_RUNTIME_STAGES is `announce` or `enabled`.
COPY app/config/runtime-stages.json /usr/src/code/app/config/runtime-stages.json
COPY --from=builder /usr/local/bin/worker-builds /usr/local/bin/worker-builds

ENTRYPOINT ["/usr/local/bin/worker-builds"]
