ARG RUST_VERSION=1.100.0

FROM rust:${RUST_VERSION}-slim-bookworm AS builder
WORKDIR /usr/src/appwrite
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

COPY rust-toolchain.toml Cargo.toml ./
COPY crates ./crates
COPY apps/worker-jobs ./apps/worker-jobs

ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-jobs/target \
    cargo build --release --locked --manifest-path apps/worker-jobs/Cargo.toml \
    && cp apps/worker-jobs/target/release/worker-jobs /usr/local/bin/worker-jobs

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY app/config /usr/src/code/app/config
COPY app/assets/fonts/inter-v8-latin-regular.ttf /usr/src/code/app/assets/fonts/inter-v8-latin-regular.ttf
COPY app/assets/security/10k-common-passwords /usr/src/code/app/assets/security/10k-common-passwords
COPY --from=builder /usr/lib/*-linux-gnu/libssl.so.3 /usr/lib/
COPY --from=builder /usr/lib/*-linux-gnu/libcrypto.so.3 /usr/lib/
COPY --from=builder /usr/local/bin/worker-jobs /usr/local/bin/worker-jobs

ENTRYPOINT ["/usr/local/bin/worker-jobs"]
