FROM composer:2.11.2@sha256:50ea4d33fdcde1adb0f045547295faa1548b33872e5f789dae5b02ce2fb5de93 AS composer

ARG TESTING=false
ENV TESTING=$TESTING

WORKDIR /usr/local/src/

COPY composer.lock /usr/local/src/
COPY composer.json /usr/local/src/

RUN composer install --ignore-platform-reqs --optimize-autoloader \
    --no-plugins --no-scripts --prefer-dist \
    `if [ "$TESTING" != "true" ]; then echo "--no-dev"; fi`

FROM appwrite/base:2.6.2@sha256:541abe0f7b66a08962250bbbf7a67e1780da3a35e4a347d891161a399dc56530 AS ffmpeg

# Same pin as utopia-php/video (docs/design.md, Dockerfile ARG FFMPEG_VERSION).
# Alpine's apk ffmpeg is an older line and is not what the library CI tests against.
# GnuTLS gives ffmpeg its https protocol: the videos worker reads S3 sources over
# a presigned URL, and without a TLS library ffmpeg has no https at all.
# Cloned from the GitHub mirror at the release tag, like every other pinned source
# the utopia libraries build; ffmpeg.org drops connections from CI runners.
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

# The utopia extension, built against the base image's own PHP headers and
# libheif so the ABI matches. The recipe is crates/extension/build.sh.
FROM appwrite/base:2.6.2@sha256:541abe0f7b66a08962250bbbf7a67e1780da3a35e4a347d891161a399dc56530 AS extension-toolchain

WORKDIR /usr/local/src

COPY rust-toolchain.toml ./
COPY crates/extension/build.sh /tmp/
RUN /tmp/build.sh toolchain

FROM extension-toolchain AS extension-build

COPY Cargo.toml Cargo.lock rustfmt.toml ./
COPY .cargo ./.cargo
COPY crates ./crates

# Stamped into phpversion('utopia') by the published image; empty here keeps the crate version.
ARG UTOPIA_EXTENSION_VERSION=""
# Unset, Cargo.toml's release profile applies. CI sets them on pull requests that change Rust.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

# The target directory and crate downloads stay out of the layer, so the layer cache holds only the library.
RUN --mount=type=cache,target=/usr/local/src/target \
    --mount=type=cache,target=/root/.cargo/registry,sharing=private \
    crates/extension/build.sh && cp target/release/libutopia.so /usr/local/src/libutopia.so

# The extension on its own, published as appwrite/utopia-extension so PHP services outside this
# image (Edge, DNS) can load the same build: COPY --from=appwrite/utopia-extension:<version>
# /utopia.so. See crates/extension/README.md.
FROM scratch AS extension

COPY --from=extension-build /usr/local/src/libutopia.so /utopia.so

# The executions queue's worker (apps/worker-executions), a static binary.
FROM extension-toolchain AS worker-executions

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/worker-executions ./apps/worker-executions

ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/src/apps/worker-executions/target \
    --mount=type=cache,target=/root/.cargo/registry,sharing=private \
    . "$HOME/.cargo/env" && cargo build --release --locked --manifest-path apps/worker-executions/Cargo.toml \
    && cp apps/worker-executions/target/release/worker-executions /usr/local/bin/worker-executions

# The mails queue's worker (apps/worker-mails), a static binary.
FROM extension-toolchain AS worker-mails

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY app/config/locale/templates ./app/config/locale/templates
COPY apps/worker-mails ./apps/worker-mails

ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

RUN --mount=type=cache,target=/usr/local/src/apps/worker-mails/target \
    --mount=type=cache,target=/root/.cargo/registry,sharing=private \
    . "$HOME/.cargo/env" && cargo build --release --locked --manifest-path apps/worker-mails/Cargo.toml \
    && cp apps/worker-mails/target/release/worker-mails /usr/local/bin/worker-mails

FROM appwrite/base:2.6.2@sha256:541abe0f7b66a08962250bbbf7a67e1780da3a35e4a347d891161a399dc56530 AS base

LABEL maintainer="team@appwrite.io"

ARG VERSION=dev
ARG DEBUG=false
ENV DEBUG=$DEBUG

ENV _APP_VERSION=$VERSION \
    _APP_HOME=https://appwrite.io

RUN if [ "$DEBUG" == "true" ]; then \
    apk add boost boost-dev; \
    fi

# Runtime libs for the source-built ffmpeg 8.1.2; mediainfo is unused by the
# worker today (probe is ffprobe) but kept until that Dockerfile comment is retired.
RUN apk add --no-cache \
        mediainfo \
        x264-libs \
        x265-libs \
        libvpx \
        opus \
        lame-libs \
        libtheora \
        libvorbis \
        gnutls \
        libstdc++ \
    && rm -rf /var/cache/apk/*

COPY --from=ffmpeg /opt/ffmpeg/bin/ffmpeg /usr/local/bin/ffmpeg
COPY --from=ffmpeg /opt/ffmpeg/bin/ffprobe /usr/local/bin/ffprobe

WORKDIR /usr/src/code

COPY --from=composer /usr/local/src/vendor /usr/src/code/vendor

# Add Source Code
COPY ./app /usr/src/code/app
COPY ./public /usr/src/code/public
COPY ./bin /usr/local/bin
COPY --from=worker-executions /usr/local/bin/worker-executions /usr/local/bin/worker-executions
COPY --from=worker-mails /usr/local/bin/worker-mails /usr/local/bin/worker-mails
COPY ./src /usr/src/code/src
COPY ./packages /usr/src/code/packages
COPY ./dev /usr/src/code/dev
COPY ./docker/opcache.ini /usr/local/etc/php/conf.d/zz-opcache.ini
COPY ./docker/php.ini /usr/local/etc/php/conf.d/zz-php.ini
COPY ./mongo-init.js /usr/src/code/mongo-init.js
COPY ./mongo-entrypoint.sh /usr/src/code/mongo-entrypoint.sh
COPY ./clickhouse-config.xml /usr/src/code/clickhouse-config.xml
COPY ./clickhouse-init.sh /usr/src/code/clickhouse-init.sh

# Add Installer Templates
COPY ./app/views/install /usr/local/share/appwrite/app/views/install
COPY ./docker-compose.yml /usr/local/share/appwrite/docker-compose.yml
COPY ./mongo-init.js /usr/local/share/appwrite/mongo-init.js
COPY ./mongo-entrypoint.sh /usr/local/share/appwrite/mongo-entrypoint.sh
COPY ./clickhouse-config.xml /usr/local/share/appwrite/clickhouse-config.xml
COPY ./clickhouse-init.sh /usr/local/share/appwrite/clickhouse-init.sh

# Set Volumes
RUN mkdir -p /storage/uploads && \
    mkdir -p /storage/imports && \
    mkdir -p /storage/cache && \
    mkdir -p /storage/config && \
    mkdir -p /storage/certificates && \
    mkdir -p /storage/functions && \
    mkdir -p /storage/videos && \
    mkdir -p /storage/videos-tmp && \
    mkdir -p /storage/debug && \
    chown -Rf www-data:www-data /storage/uploads && chmod -Rf 0755 /storage/uploads && \
    chown -Rf www-data:www-data /storage/imports && chmod -Rf 0755 /storage/imports && \
    chown -Rf www-data:www-data /storage/cache && chmod -Rf 0755 /storage/cache && \
    chown -Rf www-data:www-data /storage/config && chmod -Rf 0755 /storage/config && \
    chown -Rf www-data:www-data /storage/certificates && chmod -Rf 0755 /storage/certificates && \
    chown -Rf www-data:www-data /storage/functions && chmod -Rf 0755 /storage/functions && \
    chown -Rf www-data:www-data /storage/videos && chmod -Rf 0755 /storage/videos && \
    chown -Rf www-data:www-data /storage/videos-tmp && chmod -Rf 0755 /storage/videos-tmp && \
    chown -Rf www-data:www-data /storage/debug && chmod -Rf 0755 /storage/debug

# Executables
RUN chmod +x /usr/local/bin/doctor && \
    chmod +x /usr/local/bin/encryption && \
    chmod +x /usr/local/bin/install && \
    chmod +x /usr/local/bin/interval && \
    chmod +x /usr/local/bin/maintenance &&  \
    chmod +x /usr/local/bin/migrate && \
    chmod +x /usr/local/bin/stats-resources && \
    chmod +x /usr/local/bin/realtime && \
    chmod +x /usr/local/bin/mqtt && \
    chmod +x /usr/local/bin/schedule && \
    chmod +x /usr/local/bin/schedule-alerts && \
    chmod +x /usr/local/bin/schedule-functions && \
    chmod +x /usr/local/bin/schedule-executions && \
    chmod +x /usr/local/bin/schedule-messages && \
    chmod +x /usr/local/bin/schedule-maintenance && \
    chmod +x /usr/local/bin/sdks && \
    chmod +x /usr/local/bin/specs && \
    chmod +x /usr/local/bin/ssl && \
    chmod +x /usr/local/bin/task-time-travel && \
    chmod +x /usr/local/bin/screenshot && \
    chmod +x /usr/local/bin/test && \
    chmod +x /usr/local/bin/upgrade && \
    chmod +x /usr/local/bin/usage-setup && \
    chmod +x /usr/local/bin/vars && \
    chmod +x /usr/local/bin/queue-retry && \
    chmod +x /usr/local/bin/queue-count-failed && \
    chmod +x /usr/local/bin/queue-count-processing && \
    chmod +x /usr/local/bin/queue-count-success && \
    chmod +x /usr/local/bin/worker && \
    chmod +x /usr/local/bin/worker-alerts && \
    chmod +x /usr/local/bin/worker-builds && \
    chmod +x /usr/local/bin/worker-jobs && \
    chmod +x /usr/local/bin/worker-screenshots && \
    chmod +x /usr/local/bin/worker-certificates && \
    chmod +x /usr/local/bin/worker-databases && \
    chmod +x /usr/local/bin/worker-deletes && \
    chmod +x /usr/local/bin/worker-functions && \
    chmod +x /usr/local/bin/worker-mails && \
    chmod +x /usr/local/bin/worker-maintenance && \
    chmod +x /usr/local/bin/worker-messaging && \
    chmod +x /usr/local/bin/worker-notifications && \
    chmod +x /usr/local/bin/worker-migrations && \
    chmod +x /usr/local/bin/worker-videos && \
    chmod +x /usr/local/bin/worker-stats-resources && \
    chmod +x /usr/local/bin/worker-stats-usage && \
    chmod +x /usr/local/bin/worker-webhooks

RUN mkdir -p /etc/letsencrypt/live/ && chmod -Rf 755 /etc/letsencrypt/live/

# Registers Utopia\Image\Canvas; see crates/extension/README.md. CI's Extension job swaps in the
# build it tested with --build-context extension=<dir holding utopia.so>.
COPY --from=extension /utopia.so /usr/local/lib/php/utopia.so
RUN echo 'extension=/usr/local/lib/php/utopia.so' > /usr/local/etc/php/conf.d/utopia.ini

FROM base AS production

RUN rm -rf /usr/src/code/app/config/specs && \
    find /usr -name '*.a' -delete 2>/dev/null || true && \
    find /usr -type d -name '__pycache__' -exec rm -rf {} + 2>/dev/null || true && \
    find /usr -name '*.pyc' -delete 2>/dev/null || true

EXPOSE 80

CMD [ "php", "app/http.php" ]

FROM appwrite/base:2.6.2-xdebug@sha256:bfb1b5d646d26f64214cc196488344745292bee766862abe16c33d96f6656824 AS xdebug

FROM base AS development

# Revalidate bind-mounted source files when development workers reload.
RUN printf 'opcache.validate_timestamps=1\nopcache.revalidate_freq=0\n' > /usr/local/etc/php/conf.d/zzz-opcache-dev.ini

COPY ./docs /usr/src/code/docs
COPY ./dev /usr/src/code/dev

# appwrite/base ships without XDebug, so it cannot reach production or
# Cloud. The -xdebug tag is the same build with the extension; mounting it
# rather than copying keeps xdebug.so out of every layer unless DEBUG asked
# for it, and guarantees an ABI match because both tags are one base build.
RUN --mount=from=xdebug,source=/usr/local/lib/php/extensions,target=/tmp/extensions \
    if [ "$DEBUG" = "true" ]; then \
    cp /tmp/extensions/no-debug-non-zts-*/xdebug.so "$(php-config --extension-dir)/" && \
    cp /usr/src/code/dev/xdebug.ini /usr/local/etc/php/conf.d/xdebug.ini && \
    mkdir -p /tmp/xdebug && \
    apk add --update --no-cache openssh-client github-cli; \
    fi

EXPOSE 80
EXPOSE 8080

CMD [ "php", "app/http.php" ]
