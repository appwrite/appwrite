# syntax=docker/dockerfile:1.7
#
# Appwrite mails queue worker (apps/worker-mails).
#
#   docker build -f apps/worker-mails/Dockerfile -t appwrite/appwrite:dev-worker-mails .
#
# The build context is filtered by apps/worker-mails/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

# cargo-chef builds the dependencies in a layer of their own, which changes only with the
# manifests and Cargo.lock: a change to the source rebuilds the workspace's crates alone.
FROM rust:${RUST_VERSION}-alpine AS chef

RUN cargo install cargo-chef --locked --version 0.1.78

WORKDIR /usr/src/appwrite

# The whole Rust workspace: crates/ and the workers under apps/.
FROM chef AS planner

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps ./apps

RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder

# Unset, Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

COPY --from=planner /usr/src/appwrite/recipe.json recipe.json
RUN cargo chef cook --release --locked -p worker-mails --recipe-path recipe.json

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/locale/templates ./app/config/locale/templates
COPY apps ./apps

RUN cargo build --release --locked -p worker-mails \
    && cp target/release/worker-mails /usr/local/bin/worker-mails

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-mails /usr/local/bin/worker-mails

ENTRYPOINT ["/usr/local/bin/worker-mails"]
