import {
  getActiveProfileFeatures,
  getActiveProfileWithoutDebugOverride,
  getProfileFeaturesForCookieHeader,
} from '@/lib/console-profiles'
import { hasConsoleSessionCookieFromHeader } from '@/lib/console-session-cookie'
import {
  isPreLaunchDocumentRequest,
  isPreLaunchModeEnabled,
} from '@/lib/pre-launch'
import { isLocalDevelopmentHost } from '@/lib/sentry/environment-shared'

export type RootGuestRedirectPath = '/init' | '/sign-in'

/**
 * Console entry: opens a signed-in visitor's default organization and sends a
 * guest to sign-in. `/` does not do this where it is the homepage, so the
 * homepage is one server-rendered page for everyone.
 */
export const CONSOLE_ENTRY_PATH = '/console' as const

/**
 * Where `/` goes on the client when it does not show the homepage.
 */
export type RootHopPath = '/init' | typeof CONSOLE_ENTRY_PATH

/**
 * Route id of `/`: the marketing homepage, or a hop to the Console entry where
 * there is no marketing site (self-hosted).
 */
export const ROOT_HOME_ROUTE_ID = '/_marketing/'

export type RootHomeLoaderData = {
  view: 'home'
  /** The guest's homepage hero test variant (`HOME_HERO_TEST`). */
  hero?: string
  /** The guest's homepage products section test variant (`HOME_PRODUCTS_TEST`). */
  products?: string
}

export type RootDocumentRedirectPath = RootGuestRedirectPath

export type RootGuestRedirect = {
  url: URL
  status: 301 | 302
}

export function isRootRedirectPath(pathname: string | undefined): boolean {
  const normalized = (pathname ?? '/').replace(/\/+$/, '') || '/'
  return normalized === '/'
}

/**
 * The Console entry, legacy `/app` and `/` are blank redirect hops (no
 * marketing/console chrome), unless `/` resolved to the homepage (see
 * {@link isRootHomeMatch}).
 */
export function isConsoleRedirectHopPath(pathname: string | undefined): boolean {
  const normalized = (pathname ?? '/').replace(/\/+$/, '') || '/'
  return (
    normalized === '/' ||
    normalized === '/app' ||
    normalized === CONSOLE_ENTRY_PATH
  )
}

/** True when the rendered `/` match is showing the marketing homepage. */
export function isRootHomeMatch(
  matches: ReadonlyArray<{
    routeId?: string
    status?: string
    loaderData?: unknown
  }>,
): boolean {
  return matches.some(
    (match) =>
      match.routeId === ROOT_HOME_ROUTE_ID &&
      match.status === 'success' &&
      (match.loaderData as RootHomeLoaderData | undefined)?.view === 'home',
  )
}

function isLocalSiteRequest(request: Request): boolean {
  try {
    return isLocalDevelopmentHost(new URL(request.url).hostname)
  } catch {
    return false
  }
}

function guestRedirectUrl(
  requestUrl: string,
  pathname: RootDocumentRedirectPath,
): URL {
  const base = new URL(requestUrl)
  const target = new URL(pathname, base)
  target.search = base.search
  return target
}

/**
 * Absolute Location headers must be https on production. Behind Cloudflare,
 * `request.url` is often `http://appwrite.io/...`, which produced
 * `Location: http://appwrite.io/...` and dropped Secure session cookies.
 */
export function rootRedirectLocationPath(
  redirectUrl: URL,
): string {
  return `${redirectUrl.pathname}${redirectUrl.search}`
}

/**
 * 301 for `/sign-in` when marketing is off. Crawlers do not send a console
 * session cookie, so this is the URL they should index; a 302 would leave `/`
 * in the index with no content.
 *
 * 302 for pre-launch `/init` only.
 */
export function getRootGuestRedirectStatus(
  pathname: RootDocumentRedirectPath,
): 301 | 302 {
  return pathname === '/init' ? 302 : 301
}

/**
 * Whether `/` serves the marketing homepage for this request. It does for
 * everyone, signed in or not: the Console is entered at
 * {@link CONSOLE_ENTRY_PATH}. With marketing off (self-hosted) or pre-launch
 * on, `/` is a client-only hop instead (see {@link resolveRootHopPathname}).
 */
export function isRootHomeRequest(request: Request): boolean {
  const cookieHeader = request.headers.get('cookie')
  if (isPreLaunchModeEnabled(cookieHeader)) return false
  return getProfileFeaturesForCookieHeader(cookieHeader).marketing
}

/** True when the `/` request carries a console session cookie, valid or not. */
export function isRootSessionRequest(request: Request): boolean {
  return hasConsoleSessionCookieFromHeader(request.headers.get('cookie'))
}

/**
 * Where `/` document requests should go before the SPA boots.
 *
 * With marketing on there is no redirect: `/` server-renders the homepage for
 * everyone. Pre-launch sends everyone to `/init`. With marketing off, a guest
 * goes to `/sign-in`; a session cookie gets no redirect here, and the client
 * loader on `/` moves on to the Console entry, which calls `account.get`
 * (HttpOnly cookies are invisible to JS).
 *
 * Skipped on localhost/loopback, where the Appwrite SDK often keeps the
 * session in `localStorage` (`cookieFallback`) and the server cannot tell a
 * guest from a signed-in visitor.
 */
export function resolveRootGuestRedirect(
  request: Request,
  pathname?: string,
): RootGuestRedirect | null {
  if (process.env.TSS_PRERENDERING === 'true') return null

  const path =
    pathname ??
    (() => {
      try {
        return new URL(request.url).pathname
      } catch {
        return '/'
      }
    })()

  if (!isRootRedirectPath(path)) return null
  if (isLocalSiteRequest(request)) return null
  if (!isPreLaunchDocumentRequest(request)) return null

  const cookieHeader = request.headers.get('cookie')
  if (hasConsoleSessionCookieFromHeader(cookieHeader)) {
    if (isPreLaunchModeEnabled(cookieHeader)) {
      return {
        url: guestRedirectUrl(request.url, '/init'),
        status: getRootGuestRedirectStatus('/init'),
      }
    }
    return null
  }

  const dest: RootGuestRedirectPath | null = isPreLaunchModeEnabled(cookieHeader)
    ? '/init'
    : getActiveProfileWithoutDebugOverride().features.marketing
      ? null
      : '/sign-in'
  if (!dest) return null

  return {
    url: guestRedirectUrl(request.url, dest),
    status: getRootGuestRedirectStatus(dest),
  }
}

/**
 * Where the client loader of `/` sends the visitor, or `null` to show the
 * homepage. With marketing off the Console entry decides between the Console
 * and sign-in.
 */
export function resolveRootHopPathname(): RootHopPath | null {
  if (isPreLaunchModeEnabled()) {
    return '/init'
  }
  const { marketing } = getActiveProfileFeatures()
  if (!marketing) {
    return CONSOLE_ENTRY_PATH
  }
  return null
}
