# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite maintenance worker (apps/worker-maintenance).
#
#   docker build -f apps/worker-maintenance/Dockerfile -t appwrite/appwrite:dev-worker-maintenance .
#
# The build context is filtered by apps/worker-maintenance/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-maintenance ./apps/worker-maintenance

# Unset, apps/worker-maintenance/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-maintenance/target \
    cargo build --release --locked --manifest-path apps/worker-maintenance/Cargo.toml \
    && cp apps/worker-maintenance/target/release/worker-maintenance /usr/local/bin/worker-maintenance

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-maintenance /usr/local/bin/worker-maintenance

ENTRYPOINT ["/usr/local/bin/worker-maintenance"]
