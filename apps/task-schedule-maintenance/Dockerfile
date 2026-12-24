# syntax=docker/dockerfile:1.7
#
# Appwrite inactive maintenance scheduler (apps/task-schedule-maintenance).
#
#   docker build -f apps/task-schedule-maintenance/Dockerfile -t appwrite/appwrite:dev-task-schedule-maintenance .
#
# The build context is filtered by apps/task-schedule-maintenance/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0

# Empty unless CI supplies kache (https://github.com/kunobi-ninja/kache) as the named contexts of the
# same names, with its environment as the kache-env secret; the build is then a plain cargo build.
FROM scratch AS kache
FROM scratch AS kache-config

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/task-schedule-maintenance ./apps/task-schedule-maintenance

# Unset, apps/task-schedule-maintenance/Cargo.toml's release profile applies. CI sets these.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

# Every app builds in the one target directory, one at a time, so an app compiles only what the apps
# before it did not: most of their dependencies are the same crates with the same features.
RUN --mount=type=cache,id=appwrite-apps-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=appwrite-apps-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=appwrite-apps-target,target=/usr/src/appwrite/target,sharing=locked \
    --mount=type=bind,from=kache,target=/opt/kache \
    --mount=type=bind,from=kache-config,target=/opt/kache-config \
    --mount=type=secret,id=kache-env,required=false \
    if [ -f /run/secrets/kache-env ]; then while IFS= read -r line; do export "$line"; done < /run/secrets/kache-env; fi \
    && export KACHE_CACHE_DIR=/usr/src/appwrite/target/kache \
    && cargo build --release --locked --target-dir target --manifest-path apps/task-schedule-maintenance/Cargo.toml \
    && { [ -z "${RUSTC_WRAPPER:-}" ] || "$RUSTC_WRAPPER" daemon stop || true; } \
    && cp target/release/task-schedule-maintenance /usr/local/bin/task-schedule-maintenance

FROM gcr.io/distroless/static-debian12:nonroot AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=builder /usr/local/bin/task-schedule-maintenance /usr/local/bin/task-schedule-maintenance

ENTRYPOINT ["/usr/local/bin/task-schedule-maintenance"]
