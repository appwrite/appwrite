import {
  getHostSplitRedirectUrl,
  getRouteZone,
  isConsoleHost,
  readHostSplit,
} from '@/lib/console-host-split'
import { getRequestSiteOrigin } from '@/lib/marketing/site-origin'
import { getRuntimeConfig } from '@/lib/runtime-config'

function isPrerendering(): boolean {
  return (
    typeof window === 'undefined' && process.env.TSS_PRERENDERING === 'true'
  )
}

/** The host serving this request (SSR) or page (client), without its port. */
function currentHost(): string | null {
  try {
    return new URL(getRequestSiteOrigin()).hostname
  } catch {
    return null
  }
}

/**
 * The URL on the other host for a route served on the wrong one, or null.
 * Used by the root route's `beforeLoad`, so it covers SSR document requests
 * and client navigations (a website link to `/sign-in` reloads on the Console
 * host instead of rendering the Console on the website's origin).
 */
export function resolveHostSplitRedirect({
  pathname,
  searchStr,
  routeIds,
}: {
  pathname: string
  searchStr: string
  routeIds: readonly string[]
}): string | null {
  if (isPrerendering()) return null
  const split = readHostSplit(getRuntimeConfig())
  if (!split) return null
  const host = currentHost()
  if (!host) return null
  return getHostSplitRedirectUrl(
    split,
    host,
    getRouteZone(routeIds, pathname),
    pathname,
    searchStr,
  )
}

/** True when this page is served from the Console host of an active split. */
export function isOnConsoleHost(): boolean {
  if (isPrerendering()) return false
  const host = currentHost()
  return host !== null && isConsoleHost(readHostSplit(getRuntimeConfig()), host)
}
