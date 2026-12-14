# syntax=docker/dockerfile:1.7
#
# Appwrite screenshots queue worker (apps/worker-screenshots).
#
#   docker build -f apps/worker-screenshots/Dockerfile -t appwrite/appwrite:dev-worker-screenshots .
#
# The build context is filtered by apps/worker-screenshots/Dockerfile.dockerignore.

# The base image's Rust. rust-toolchain.toml decides the compiler: the builder installs its
# channel when the two differ, so keeping this in step only saves that download.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

# The compiler CI and every other build of the workspace use.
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

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-screenshots /usr/local/bin/worker-screenshots

ENTRYPOINT ["/usr/local/bin/worker-screenshots"]
