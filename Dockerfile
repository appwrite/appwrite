FROM composer:2.11.2@sha256:50ea4d33fdcde1adb0f045547295faa1548b33872e5f789dae5b02ce2fb5de93 AS composer

ARG TESTING=false
ENV TESTING=$TESTING

WORKDIR /usr/local/src/

COPY composer.lock /usr/local/src/
COPY composer.json /usr/local/src/

RUN composer install --ignore-platform-reqs --optimize-autoloader \
    --no-plugins --no-scripts --prefer-dist \
    `if [ "$TESTING" != "true" ]; then echo "--no-dev"; fi`

FROM appwrite/base:2.7.4@sha256:b1986dc723d965d3c3321a490d6767a2094664f17d58589909386a571b2fc9c1 AS ffmpeg

# The FFmpeg line packages/video is written against (docs/design.md).
# Alpine's apk ffmpeg is an older line.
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

# Empty unless CI supplies kache (https://github.com/kunobi-ninja/kache) as the named contexts of the
# same names, with its environment as the kache-env secret; the build is then a plain cargo build.
FROM scratch AS kache
FROM scratch AS kache-config

# The utopia extension, built against the base image's own PHP headers and
# libheif so the ABI matches. The recipe is crates/extension/build.sh.
FROM appwrite/base:2.7.4@sha256:b1986dc723d965d3c3321a490d6767a2094664f17d58589909386a571b2fc9c1 AS extension-toolchain

WORKDIR /usr/local/src

COPY rust-toolchain.toml ./
COPY crates/extension/build.sh /tmp/
RUN /tmp/build.sh toolchain

# The PHP specs task needs a musl executable in this Alpine image.
FROM extension-toolchain AS spec-exporter
COPY Cargo.toml Cargo.lock rustfmt.toml ./
COPY .cargo ./.cargo
COPY crates ./crates
# Cargo resolves the optional tasks in the appwrite manifest even for package builds.
COPY apps/task-schedule-alerts/Cargo.toml ./apps/task-schedule-alerts/
COPY apps/task-schedule-alerts/src/lib.rs ./apps/task-schedule-alerts/src/
COPY apps/task-schedule-executions/Cargo.toml ./apps/task-schedule-executions/
COPY apps/task-schedule-executions/src/lib.rs ./apps/task-schedule-executions/src/
COPY apps/task-schedule-functions/Cargo.toml ./apps/task-schedule-functions/
COPY apps/task-schedule-functions/src/lib.rs ./apps/task-schedule-functions/src/
COPY apps/task-stats-resources/Cargo.toml ./apps/task-stats-resources/
COPY apps/task-stats-resources/src/lib.rs ./apps/task-stats-resources/src/
# Use a dedicated cache so Cargo can build alongside the PHP extension.
# The SDK tests run spec-routes and specs. Skip debug data and server optimizations.
RUN --mount=type=cache,id=appwrite-spec-exporter,target=/usr/local/src/target \
    --mount=type=cache,target=/root/.cargo/registry,sharing=private \
    --mount=type=bind,from=kache,target=/opt/kache \
    --mount=type=bind,from=kache-config,target=/opt/kache-config \
    --mount=type=secret,id=kache-env,required=false \
    if [ -f /run/secrets/kache-env ]; then while IFS= read -r line; do export "$line"; done < /run/secrets/kache-env; fi \
    && export KACHE_CACHE_DIR=/usr/local/src/target/kache \
    && apk add --no-cache openssl-dev && . "$HOME/.cargo/env" \
    && cargo build --locked --config profile.dev.debug=0 --config profile.dev.incremental=false -p appwrite-server \
    && { [ -z "${RUSTC_WRAPPER:-}" ] || "$RUSTC_WRAPPER" daemon stop || true; } \
    && cp target/debug/appwrite-rust /usr/local/bin/appwrite-rust

# Published by route-exporter.yml, so a consumer need not compile the exporter.
FROM scratch AS route-exporter

COPY --from=spec-exporter /usr/local/bin/appwrite-rust /appwrite-rust

FROM extension-toolchain AS extension-build

COPY Cargo.toml Cargo.lock rustfmt.toml ./
COPY .cargo ./.cargo
COPY crates ./crates
# Cargo resolves the optional tasks in the appwrite manifest even for package builds.
COPY apps/task-schedule-alerts/Cargo.toml ./apps/task-schedule-alerts/
COPY apps/task-schedule-alerts/src/lib.rs ./apps/task-schedule-alerts/src/
COPY apps/task-schedule-executions/Cargo.toml ./apps/task-schedule-executions/
COPY apps/task-schedule-executions/src/lib.rs ./apps/task-schedule-executions/src/
COPY apps/task-schedule-functions/Cargo.toml ./apps/task-schedule-functions/
COPY apps/task-schedule-functions/src/lib.rs ./apps/task-schedule-functions/src/
COPY apps/task-stats-resources/Cargo.toml ./apps/task-stats-resources/
COPY apps/task-stats-resources/src/lib.rs ./apps/task-stats-resources/src/

# Stamped into phpversion('utopia') by the published image; empty here keeps the crate version.
ARG UTOPIA_EXTENSION_VERSION=""
# Unset, Cargo.toml's release profile applies. CI sets these.
ARG CARGO_PROFILE_RELEASE_LTO
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS

# The target directory and crate downloads stay out of the layer, so the layer cache holds only the library.
RUN --mount=type=cache,target=/usr/local/src/target \
    --mount=type=cache,target=/root/.cargo/registry,sharing=private \
    --mount=type=bind,from=kache,target=/opt/kache \
    --mount=type=bind,from=kache-config,target=/opt/kache-config \
    --mount=type=secret,id=kache-env,required=false \
    if [ -f /run/secrets/kache-env ]; then while IFS= read -r line; do export "$line"; done < /run/secrets/kache-env; fi \
    && export KACHE_CACHE_DIR=/usr/local/src/target/kache \
    && crates/extension/build.sh \
    && { [ -z "${RUSTC_WRAPPER:-}" ] || "$RUSTC_WRAPPER" daemon stop || true; } \
    && cp target/release/libutopia.so /usr/local/src/libutopia.so

# The extension on its own, published as appwrite/utopia-extension so PHP services outside this
# image (Edge, DNS) can load the same build: COPY --from=appwrite/utopia-extension:<version>
# /utopia.so. See crates/extension/README.md.
FROM scratch AS extension

COPY --from=extension-build /usr/local/src/libutopia.so /utopia.so

FROM appwrite/base:2.7.4@sha256:b1986dc723d965d3c3321a490d6767a2094664f17d58589909386a571b2fc9c1 AS base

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
    chmod +x /usr/local/bin/worker && \
    chmod +x /usr/local/bin/worker-alerts && \
    chmod +x /usr/local/bin/worker-builds && \
    chmod +x /usr/local/bin/worker-jobs && \
    chmod +x /usr/local/bin/worker-certificates && \
    chmod +x /usr/local/bin/worker-databases && \
    chmod +x /usr/local/bin/worker-deletes && \
    chmod +x /usr/local/bin/worker-maintenance && \
    chmod +x /usr/local/bin/worker-messaging && \
    chmod +x /usr/local/bin/worker-notifications && \
    chmod +x /usr/local/bin/worker-migrations && \
    chmod +x /usr/local/bin/worker-videos && \
    chmod +x /usr/local/bin/worker-stats-resources && \
    chmod +x /usr/local/bin/worker-stats-usage

RUN mkdir -p /etc/letsencrypt/live/ && chmod -Rf 755 /etc/letsencrypt/live/

COPY --from=spec-exporter /usr/local/bin/appwrite-rust /usr/local/bin/appwrite-rust

# Registers Utopia\Image\Canvas; see crates/extension/README.md. CI's Extension job swaps in the
# build it tested with --build-context extension=<dir holding utopia.so>.
COPY --from=extension /utopia.so /usr/local/lib/php/utopia.so
RUN echo 'extension=/usr/local/lib/php/utopia.so' > /usr/local/etc/php/conf.d/utopia.ini

FROM base AS production

# The SDK renderer reads Markdown descriptions from the route declarations.
COPY ./docs/references /usr/src/code/docs/references

RUN rm -rf /usr/src/code/app/config/specs && \
    find /usr -name '*.a' -delete 2>/dev/null || true && \
    find /usr -type d -name '__pycache__' -exec rm -rf {} + 2>/dev/null || true && \
    find /usr -name '*.pyc' -delete 2>/dev/null || true

EXPOSE 80

CMD [ "php", "app/http.php" ]

FROM appwrite/base:2.7.4-xdebug@sha256:2f4c115500f7fd53e326f6e04bc93ff07c1d5ac746d61aed0895ef774835f1b8 AS xdebug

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
