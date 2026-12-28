import { getDebugEndpointBaseUrl } from '@/lib/debug-endpoint'
import { getRuntimeConfig } from '@/lib/runtime-config'
import { resolveAppwriteEndpointFallback } from '@/lib/runtime-config-shared'

/**
 * True when the endpoint host is a known multi-region Appwrite cloud host
 * (e.g. cloud.appwrite.io or cloud.staging.appwrite.io). For those hosts we
 * build regional URLs by prefixing the region subdomain; for single-node or
 * custom hosts we do not add a region subdomain.
 */
function isMultiRegionSupported(url: URL): boolean {
  const host = url.hostname.toLowerCase()
  return (
    host === 'cloud.appwrite.io' ||
    host.endsWith('.cloud.appwrite.io') ||
    host === 'cloud.staging.appwrite.io' ||
    host.endsWith('.cloud.staging.appwrite.io')
  )
}

/**
 * Single source of truth for API endpoints.
 * - Debug override (from debug menu) takes precedence when set.
 * - No region: returns base endpoint (override, runtime env, or profile-aware fallback).
 * - With region: when the base is a multi-region cloud host, returns
 *   region-specific endpoint by prefixing the region subdomain to the base
 *   host (e.g. base https://cloud.staging.appwrite.io/v1 -> https://fra.cloud.staging.appwrite.io/v1).
 *   Follows the same pattern as the reference Console (getApiEndpoint + getSubdomain).
 */
export function getApiEndpoint(region?: string): string {
  let baseEndpoint: string

  if (typeof window !== 'undefined') {
    const debugBase = getDebugEndpointBaseUrl()
    if (debugBase) {
      baseEndpoint = debugBase
    } else {
      const config = getRuntimeConfig()
      baseEndpoint =
        config.appwriteEndpoint ||
        resolveAppwriteEndpointFallback(config.consoleProfile, window.location)
    }
  } else {
    const config = getRuntimeConfig()
    baseEndpoint =
      config.appwriteEndpoint ||
      resolveAppwriteEndpointFallback(config.consoleProfile)
  }

  if (!baseEndpoint) {
    throw new Error('VITE_APPWRITE_ENDPOINT is not configured')
  }

  let url: URL
  try {
    url = new URL(baseEndpoint)
  } catch {
    throw new Error('VITE_APPWRITE_ENDPOINT is not a valid URL')
  }

  const protocol = url.protocol
  const hostname = url.hostname
  const hostWithPort = url.port ? `${hostname}:${url.port}` : hostname

  const subdomain =
    region &&
    region.trim().toLowerCase() !== 'unknown' &&
    isMultiRegionSupported(url)
      ? `${region.trim().toLowerCase().replace(/\s+/g, '')}.`
      : ''

  return `${protocol}//${subdomain}${hostWithPort}/v1`
}

/**
 * Origin of the API when it is not the page's own (Cloud: the Console is on
 * `appwrite.io`, the API on `cloud.appwrite.io`), for a `preconnect` hint.
 * `null` when it is the same origin or not configured.
 */
export function getCrossOriginApiOrigin(siteOrigin: string): string | null {
  try {
    const origin = new URL(getApiEndpoint()).origin
    return origin === siteOrigin ? null : origin
  } catch {
    return null
  }
}

/** Compact endpoint label: host (with port when non-default) and path, without protocol. */
export function formatApiEndpointDisplay(endpoint: string): string {
  if (!endpoint) return ''

  try {
    const url = new URL(endpoint)
    const pathname = url.pathname || '/v1'
    return `${url.host}${pathname}`
  } catch {
    const match = endpoint.match(/https?:\/\/([^/]+)(\/.*)?/)
    if (match) {
      return `${match[1]}${match[2] || '/v1'}`
    }
    return endpoint.replace(/^https?:\/\//, '')
  }
}

/** Base endpoint (console / default). Use for console-level URLs. */
export function getBaseEndpoint(): string {
  return getApiEndpoint()
}
