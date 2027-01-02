#!/usr/bin/env bash
set -euo pipefail

if [[ -z "${CLOUDFLARE_CACHE_PURGE_TOKEN:-}" ]]; then
  echo "Skipping Cloudflare cache purge: CONSOLE_PRODUCTION_CLOUDFLARE_CACHE_PURGE_TOKEN is not configured."
  exit 0
fi

: "${ENTRY_ASSET:?Set ENTRY_ASSET (e.g. index-Abc12345.js)}"
ZONE_ID="${CLOUDFLARE_ZONE_ID:-b2d0e62383d3c0f6299efab107af2c7a}"
PURGE_HOST="${CLOUDFLARE_PURGE_HOST:-appwrite.io}"
PROBE_URL="${ROLLOUT_PROBE_URL:-https://appwrite.io/sign-in}"
REQUIRED_CONSECUTIVE="${ROLLOUT_REQUIRED_CONSECUTIVE:-10}"
MAX_WAIT_SECONDS="${ROLLOUT_MAX_WAIT_SECONDS:-600}"
POLL_INTERVAL_SECONDS="${ROLLOUT_POLL_INTERVAL_SECONDS:-15}"

echo "Waiting for all pods behind ${PROBE_URL} to serve ${ENTRY_ASSET} (${REQUIRED_CONSECUTIVE} consecutive probes, max ${MAX_WAIT_SECONDS}s)..."

deadline=$((SECONDS + MAX_WAIT_SECONDS))
rolled_out=false

while (( SECONDS < deadline )); do
  hits=0
  for (( i = 1; i <= REQUIRED_CONSECUTIVE; i++ )); do
    body=$(curl -fsSL --compressed --max-time 15 -H 'Cache-Control: no-cache' "$PROBE_URL" 2>/dev/null || true)
    if [[ "$body" == *"$ENTRY_ASSET"* ]]; then
      hits=$((hits + 1))
    else
      break
    fi
  done

  echo "Rollout probe: ${hits}/${REQUIRED_CONSECUTIVE} responses serving ${ENTRY_ASSET}"
  if (( hits >= REQUIRED_CONSECUTIVE )); then
    rolled_out=true
    break
  fi
  sleep "$POLL_INTERVAL_SECONDS"
done

if [[ "$rolled_out" != "true" ]]; then
  echo "::warning::Timed out waiting for ${ENTRY_ASSET} on all pods after ${MAX_WAIT_SECONDS}s; proceeding with cache purge anyway."
fi

echo "Purging Cloudflare cache for host ${PURGE_HOST} (zone ${ZONE_ID})..."
purge_response=$(curl -sS --max-time 30 \
  -X POST "https://api.cloudflare.com/client/v4/zones/${ZONE_ID}/purge_cache" \
  -H "Authorization: Bearer ${CLOUDFLARE_CACHE_PURGE_TOKEN}" \
  -H "Content-Type: application/json" \
  --data "{\"hosts\":[\"${PURGE_HOST}\"]}")

if jq -e '.success == true' >/dev/null 2>&1 <<<"$purge_response"; then
  echo "Cloudflare host cache purge succeeded for ${PURGE_HOST}."
  exit 0
fi

# Non-Enterprise plans reject purge-by-host (code 1097); fall back to zone purge.
if jq -e '.errors[]? | select(.code == 1097)' >/dev/null 2>&1 <<<"$purge_response"; then
  echo "Host-scoped purge requires Enterprise; falling back to zone purge for ${ZONE_ID}..."
  fallback_response=$(curl -sS --max-time 30 \
    -X POST "https://api.cloudflare.com/client/v4/zones/${ZONE_ID}/purge_cache" \
    -H "Authorization: Bearer ${CLOUDFLARE_CACHE_PURGE_TOKEN}" \
    -H "Content-Type: application/json" \
    --data '{"purge_everything":true}')
  if jq -e '.success == true' >/dev/null 2>&1 <<<"$fallback_response"; then
    echo "Cloudflare zone cache purge succeeded for ${ZONE_ID}."
    exit 0
  fi
  echo "Cloudflare fallback zone purge failed: ${fallback_response}" >&2
  exit 1
fi

echo "Cloudflare host cache purge failed: ${purge_response}" >&2
exit 1
