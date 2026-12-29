# syntax=docker/dockerfile:1.7
#
# Appwrite errors queue worker (apps/worker-errors).
#
#   docker build -f apps/worker-errors/Dockerfile -t appwrite/appwrite:dev-worker-errors .
#
# The build context is filtered by apps/worker-errors/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml ./
COPY crates ./crates
COPY apps/worker-errors ./apps/worker-errors

# Unset, apps/worker-errors/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-errors/target \
    cargo build --release --locked --manifest-path apps/worker-errors/Cargo.toml \
    && cp apps/worker-errors/target/release/worker-errors /usr/local/bin/worker-errors

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-errors /usr/local/bin/worker-errors

ENTRYPOINT ["/usr/local/bin/worker-errors"]
