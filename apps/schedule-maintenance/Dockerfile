# syntax=docker/dockerfile:1.7
#
# Appwrite inactive maintenance scheduler (apps/schedule-maintenance).
#
#   docker build -f apps/schedule-maintenance/Dockerfile -t appwrite/appwrite:dev-schedule-maintenance .
#
# The build context is filtered by apps/schedule-maintenance/Dockerfile.dockerignore.

# Matches rust-toolchain.toml and the workspace rust-version.
ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/schedule-maintenance ./apps/schedule-maintenance

# Unset, apps/schedule-maintenance/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/schedule-maintenance/target \
    cargo build --release --locked --manifest-path apps/schedule-maintenance/Cargo.toml \
    && cp apps/schedule-maintenance/target/release/schedule-maintenance /usr/local/bin/schedule-maintenance

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/schedule-maintenance /usr/local/bin/schedule-maintenance

ENTRYPOINT ["/usr/local/bin/schedule-maintenance"]
