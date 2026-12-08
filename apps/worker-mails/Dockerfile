# syntax=docker/dockerfile:1.7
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
# The workspace names every app, so Cargo needs the other worker's manifest to load it. A
# placeholder stands in for its source, which this image does not build.
COPY apps/worker-executions/Cargo.toml ./apps/worker-executions/Cargo.toml
RUN mkdir apps/worker-executions/src && echo 'fn main() {}' > apps/worker-executions/src/main.rs

# Unset, Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/target \
    cargo build --release --locked -p worker-mails \
    && cp target/release/worker-mails /usr/local/bin/worker-mails

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/worker-mails /usr/local/bin/worker-mails

ENTRYPOINT ["/usr/local/bin/worker-mails"]
