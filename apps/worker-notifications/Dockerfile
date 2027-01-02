# syntax=docker/dockerfile:1.29@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183

ARG RUST_VERSION=1.100.0
FROM rust:${RUST_VERSION}-alpine AS builder
WORKDIR /usr/src/appwrite
COPY rust-toolchain.toml Cargo.toml ./
RUN rustup toolchain install
COPY crates ./crates
COPY apps ./apps

ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-notifications/target \
    cargo build --release --locked --manifest-path apps/worker-notifications/Cargo.toml \
    && cp apps/worker-notifications/target/release/worker-notifications /usr/local/bin/worker-notifications

FROM gcr.io/distroless/static-debian12:nonroot AS production
LABEL maintainer="team@appwrite.io"
ARG VERSION=dev
ENV _APP_VERSION=$VERSION
COPY --from=builder /usr/local/bin/worker-notifications /usr/local/bin/worker-notifications
COPY app/config /usr/src/code/app/config
COPY app/assets/fonts /usr/src/code/app/assets/fonts
COPY app/assets/security /usr/src/code/app/assets/security
ENTRYPOINT ["/usr/local/bin/worker-notifications"]
