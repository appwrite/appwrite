# Only the final stage runs on the target platform, so arm64 cross-builds
# from an amd64 runner without emulating Bun.
FROM --platform=$BUILDPLATFORM oven/bun:1.4@sha256:3aa040e5445efa09d75bb428a64ba50db13e2b3ac9b6b0c7f145615f62b2ee18 AS base

WORKDIR /app
COPY package.json package.json
COPY bun.lock bun.lock

FROM base AS build

# Brand constants are identical across environments, so they stay inlined by Vite
# (import.meta.env.VITE_*) at build time. All per-environment public config
# (endpoint, profile, fingerprint key, growth endpoint, Stripe key, Sentry DSN,
# instrumentation/Plausible script srcs) is now supplied at RUNTIME via the
# container env and injected into the browser by runtime-config.ts - so a single
# image uses runtime application config. CDN_ORIGIN is baked into asset URLs.
ARG CDN_ORIGIN
ENV CDN_ORIGIN=${CDN_ORIGIN}

ARG VITE_APPWRITE_PROJECT_ID
ENV VITE_APPWRITE_PROJECT_ID=${VITE_APPWRITE_PROJECT_ID}

ARG VITE_COMPANY_NAME
ENV VITE_COMPANY_NAME=${VITE_COMPANY_NAME}

ARG VITE_CONTACT_SALES_URL
ENV VITE_CONTACT_SALES_URL=${VITE_CONTACT_SALES_URL}

ARG VITE_PRIVACY_EMAIL
ENV VITE_PRIVACY_EMAIL=${VITE_PRIVACY_EMAIL}

RUN bun install --frozen-lockfile
COPY . .
# Prerender scope (`none`, `core`, `full`) and concurrency are build-only args
# placed after `bun install` so changing scope preserves the dependency layer.
ARG SITES_PRERENDER_SCOPE=core
ARG SITES_PRERENDER_CONCURRENCY=1
# FOR_SITES=true disables client/server sourcemaps and enables build-time prerendering.
# SKIP_SPECS_COPY=1 avoids duplicating @appwrite.io/specs (~885 MB) into dist/specs
# because prod-deps already ships it at /app/node_modules/@appwrite.io/specs.
RUN --mount=type=secret,id=sentry_auth_token \
    SENTRY_AUTH_TOKEN="$(cat /run/secrets/sentry_auth_token 2>/dev/null || true)" \
    SKIP_SPECS_COPY=1 FOR_SITES=true \
    SITES_PRERENDER_SCOPE="${SITES_PRERENDER_SCOPE}" \
    SITES_PRERENDER_CONCURRENCY="${SITES_PRERENDER_CONCURRENCY}" \
    bun run build:node

FROM base AS prod-deps

# Native optional dependencies (sharp, rolldown) must match the target arch.
ARG TARGETARCH
RUN bun install --frozen-lockfile --production --os=linux \
    --cpu="$([ "${TARGETARCH}" = amd64 ] && echo x64 || echo "${TARGETARCH}")"

FROM oven/bun:1.4@sha256:3aa040e5445efa09d75bb428a64ba50db13e2b3ac9b6b0c7f145615f62b2ee18 AS final

WORKDIR /app

ENV NODE_ENV=production
ENV PORT=3000
ENV APPWRITE_SPECS_ROOT=/app/node_modules/@appwrite.io/specs

# librsvg (Sharp SVG export) resolves fonts via fontconfig on Linux, not SVG @font-face.
# oven/bun lags Debian security updates, so upgrade the base packages too.
RUN apt-get update \
  && apt-get upgrade -y \
  && apt-get install -y --no-install-recommends fontconfig fonts-liberation \
  && rm -rf /var/lib/apt/lists/*

COPY --from=build /app/public/fonts-ttf/ /usr/share/fonts/appwrite/
RUN fc-cache -f

# server.ts (Bun.serve) serves dist/client and the dist/server SSR handler
COPY --from=build /app/dist/ dist
COPY --from=prod-deps /app/node_modules/ node_modules
COPY server.ts server.ts

# WORKAROUND: server.ts imports a handful of modules from src/ at runtime that
# aren't bundled into dist (marketing/marketing-build-paths, runtime-config-shared, and
# their transitive imports). Cherry-picking individual files here is fragile -
# every new local import in that tree silently breaks the production image while
# dev/CI stay green. Until server.ts and its runtime deps are bundled into a
# self-contained dist, copy the whole src/ tree so transitive imports resolve.
COPY src/ src/

EXPOSE 3000

# Probe /health via bun - the image ships no curl/wget.
HEALTHCHECK \
  --interval=30s \
  --timeout=5s \
  --retries=3 \
  --start-period=30s \
  CMD bun -e ' \
    fetch(`http://localhost:${process.env.PORT || 3000}/health`) \
      .then((r) => process.exit(r.ok ? 0 : 1)) \
      .catch(() => process.exit(1))'

# Preload Sentry before server.ts so boot-time import failures are reported.
CMD ["bun", "--preload", "./src/lib/sentry/init-server.ts", "./server.ts"]
