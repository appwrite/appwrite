# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Appwrite videos queue worker (apps/worker-videos).
#
#   docker build -f apps/worker-videos/Dockerfile -t appwrite/appwrite:dev-worker-videos .
#
# The build context is filtered by apps/worker-videos/Dockerfile.dockerignore.

ARG RUST_VERSION=1.100.0
ARG ALPINE_VERSION=3.23@sha256:469c9ea410b9215eaee7976ba6c0639039b444be8e5d638f7abbada189971eb2

FROM rust:${RUST_VERSION}-alpine AS builder

WORKDIR /usr/src/appwrite

COPY rust-toolchain.toml ./
RUN rustup toolchain install

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-videos ./apps/worker-videos
# Compiled in: the languages a caption track may name.
COPY app/config/locale/languages.json ./app/config/locale/languages.json

# Unset, apps/worker-videos/Cargo.toml's release profile applies. CI sets these on pull requests.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=private \
    --mount=type=cache,target=/usr/local/cargo/git,sharing=private \
    --mount=type=cache,target=/usr/src/appwrite/apps/worker-videos/target \
    cargo build --release --locked --manifest-path apps/worker-videos/Cargo.toml \
    && cp apps/worker-videos/target/release/worker-videos /usr/local/bin/worker-videos

FROM alpine:${ALPINE_VERSION} AS ffmpeg

# The FFmpeg line crates/utopia/video is written against (packages/video/docs/design.md).
# Alpine's apk ffmpeg is an older line.
# GnuTLS gives ffmpeg its https protocol: the worker reads S3 sources over a presigned
# URL, and without a TLS library ffmpeg has no https at all.
# Cloned from the GitHub mirror at the release tag; ffmpeg.org drops connections from CI
# runners.
ARG FFMPEG_VERSION=8.1.2

RUN apk add --no-cache \
        build-base nasm pkgconf git \
        x264-dev x265-dev libvpx-dev opus-dev lame-dev zlib-dev \
        libtheora-dev libvorbis-dev gnutls-dev \
    && git clone --depth 1 --branch "n${FFMPEG_VERSION}" https://github.com/FFmpeg/FFmpeg.git /tmp/ffmpeg \
    && cd /tmp/ffmpeg \
    && ./configure \
        --prefix=/opt/ffmpeg \
        --enable-gpl \
        --enable-libx264 \
        --enable-libx265 \
        --enable-libvpx \
        --enable-libopus \
        --enable-libmp3lame \
        --enable-libtheora \
        --enable-libvorbis \
        --enable-gnutls \
        --disable-debug \
        --disable-doc \
        --disable-ffplay \
    && make -j"$(nproc)" \
    && make install \
    && rm -rf /tmp/ffmpeg
# The programs with the loader and libraries they link, to lay over an image that has none.
RUN mkdir -p /out/usr/local/bin \
    && cp /opt/ffmpeg/bin/ffmpeg /opt/ffmpeg/bin/ffprobe /out/usr/local/bin/ \
    && { ldd /opt/ffmpeg/bin/ffmpeg && ldd /opt/ffmpeg/bin/ffprobe; } \
        | awk '$1 ~ /^\/lib/ {print $1} $3 ~ /^\// {print $3}' | sort -u \
        | while read -r lib; do \
            mkdir -p "/out$(dirname "$lib")" && cp -L "$lib" "/out$lib" || exit 1; \
        done

# Runs as root: self-hosted CE shares the appwrite-uploads and appwrite-videos volumes with the
# appwrite container, which writes as root; object-storage deployments can still set runAsNonRoot.
FROM gcr.io/distroless/static-debian12@sha256:d75cdd72874d4790092fcb1b058493ecf6bb5bf2b2b897045b00ff01d91843f2 AS production

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ENV _APP_VERSION=$VERSION

COPY --from=ffmpeg /out/ /
COPY --from=builder /usr/local/bin/worker-videos /usr/local/bin/worker-videos
# Fails the build when a library is missing.
RUN ["/usr/local/bin/ffmpeg", "-hide_banner", "-version"]
RUN ["/usr/local/bin/ffprobe", "-hide_banner", "-version"]

ENTRYPOINT ["/usr/local/bin/worker-videos"]
