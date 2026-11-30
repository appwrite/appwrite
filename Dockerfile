# renovate: datasource=github-tags depName=FFmpeg/FFmpeg extractVersion=^n(?<version>.+)$
ARG FFMPEG_VERSION=8.1.2
ARG PHP_VERSION=8.2
# renovate: datasource=github-tags depName=swoole/swoole-src
ARG SWOOLE_VERSION=v6.2.6

FROM php:${PHP_VERSION}-cli-alpine AS ffmpeg

ARG FFMPEG_VERSION

RUN apk add --no-cache \
    build-base nasm pkgconf git \
    x264-dev x265-dev libvpx-dev opus-dev lame-dev zlib-dev \
    libtheora-dev libvorbis-dev

# Cloned from the GitHub mirror at the release tag, like swoole below. ffmpeg.org
# resets or times out connections from CI runners, and retries do not outlast it.
RUN git clone --depth 1 --branch "n${FFMPEG_VERSION}" https://github.com/FFmpeg/FFmpeg.git /tmp/ffmpeg \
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
        --disable-debug \
        --disable-doc \
        --disable-ffplay \
    && make -j"$(nproc)" \
    && make install \
    && /opt/ffmpeg/bin/ffmpeg -version \
    && rm -rf /tmp/ffmpeg

# Built from source, pinned, in its own stage so it compiles alongside ffmpeg
# rather than after it. Only the tests need it: the library itself has no swoole
# dependency, it just has to keep yielding when a caller runs it in a coroutine,
# and that is only provable with the real scheduler.
FROM php:${PHP_VERSION}-cli-alpine AS swoole

ARG SWOOLE_VERSION

RUN apk add --no-cache \
    build-base autoconf openssl-dev linux-headers git file \
    && git clone --depth 1 --branch "${SWOOLE_VERSION}" https://github.com/swoole/swoole-src.git /tmp/swoole \
    && cd /tmp/swoole \
    && phpize \
    && ./configure \
    && make -j"$(nproc)" \
    && make install \
    && mkdir -p /ext \
    && cp "$(php-config --extension-dir)/swoole.so" /ext/swoole.so \
    && rm -rf /tmp/swoole

FROM composer:2@sha256:5b2137f112f939a92788ceb5e55f54859d9dbf467a44037cf7760bdda949f365 AS vendor

ARG TESTING=false

WORKDIR /usr/local/src/

COPY composer.json composer.lock /usr/local/src/

# No --ignore-platform-reqs: the lock is resolved against the oldest supported
# PHP, so anything that would not run in this image should fail the build rather
# than install and break at runtime.
RUN composer install --optimize-autoloader \
    --no-plugins --no-scripts --prefer-dist \
    $(test "$TESTING" = "true" || echo "--no-dev")

FROM php:${PHP_VERSION}-cli-alpine AS final

LABEL maintainer="team@appwrite.io"

ENV TZ=UTC

RUN ln -snf /usr/share/zoneinfo/$TZ /etc/localtime && echo $TZ > /etc/timezone

RUN apk add --no-cache \
    x264-libs x265-libs libvpx opus lame-libs libtheora libvorbis libstdc++

COPY --from=ffmpeg /opt/ffmpeg/bin/ffmpeg /opt/ffmpeg/bin/ffprobe /usr/local/bin/

COPY --from=swoole /ext/swoole.so /ext/swoole.so

RUN cp /ext/swoole.so "$(php-config --extension-dir)/" \
    && echo extension=swoole.so > /usr/local/etc/php/conf.d/swoole.ini \
    && rm -rf /ext

# Enough headroom for a cold phpstan run, which needs more than the 128M default.
RUN mv "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini" \
    && echo "memory_limit=1024M" >> "$PHP_INI_DIR/php.ini"

WORKDIR /usr/src/code

COPY --from=vendor /usr/local/src/vendor /usr/src/code/vendor

# Add Source Code
COPY ./src /usr/src/code/src
COPY ./tests /usr/src/code/tests
COPY ./composer.json /usr/src/code/composer.json
COPY ./phpunit.xml /usr/src/code/phpunit.xml
COPY ./phpstan.neon /usr/src/code/phpstan.neon
COPY ./pint.json /usr/src/code/pint.json

# Asserted rather than printed: without this the coroutine suite would go back to
# skipping itself, and a skipped test is quiet about being absent.
RUN ffmpeg -version && ffprobe -version \
    && php --ri swoole > /dev/null \
    && php -r 'exit(extension_loaded("swoole") ? 0 : 1);'

CMD [ "tail", "-f", "/dev/null" ]
