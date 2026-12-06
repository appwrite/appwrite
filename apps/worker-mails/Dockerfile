# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite mails queue worker (apps/worker-mails).
#
#   docker build -f apps/worker-mails/Dockerfile -t appwrite/appwrite:dev-worker-mails .
#
# The build context is filtered by apps/worker-mails/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/locale/templates ./app/config/locale/templates
COPY apps/worker-mails ./apps/worker-mails

# Unset, apps/worker-mails/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-mails/target \
    cargo build --release --locked --manifest-path apps/worker-mails/Cargo.toml \
    && cp apps/worker-mails/target/release/worker-mails /usr/local/bin/worker-mails

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-mails /usr/local/bin/worker-mails

ENTRYPOINT ["/usr/local/bin/worker-mails"]
