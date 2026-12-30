/**
 * The Console and the website on separate hosts: Console routes are served from
 * the Console origin (cloud.appwrite.io) and the website from the website origin
 * (appwrite.io), so the Console's pages stop counting towards the website's
 * page-experience data.
 *
 * Both hosts run this same app. A request on the wrong host for its route is
 * sent to the other one with the same path and query: by the root route's
 * `beforeLoad` on SSR and client navigations, and by `server.ts` for
 * prerendered HTML, which it bypasses on the Console host so SSR decides.
 *
 * Off unless `VITE_CONSOLE_ORIGIN` and `VITE_WEBSITE_ORIGIN` are both set to
 * different hosts, so self-hosted and local builds serve everything from one
 * host as before.
 *
 * Bun runs `server.ts` raw, so this module stays free of path aliases and
 * `import.meta.env`.
 */
import { normalizeRequestHost } from './seo/indexing'

export interface HostSplit {
  consoleOrigin: string
  websiteOrigin: string
}

export type HostZone = 'console' | 'website'

/** Temporary until the split is verified per environment; then 301. */
export const HOST_SPLIT_REDIRECT_STATUS = 302

/** Route groups whose pages belong to the Console host. */
export const CONSOLE_ROUTE_GROUPS = ['/_auth', '/_protected', '/_public']

/** Route groups whose pages belong to the website host. */
export const WEBSITE_ROUTE_GROUPS = ['/_marketing', '/docs']

/**
 * Console pages outside the route groups: the project transfer page (linked
 * from transfer emails) and the domain checkout's return page.
 */
export const CONSOLE_ROUTE_IDS = ['/transfer', '/domains/continue']

/**
 * Pages outside the route groups that are served on both hosts: they only
 * redirect (Beep installs, the Discord invite, affiliate links, `llms` text
 * aliases) or embed (the player). A page route outside the groups must be in
 * this list or {@link CONSOLE_ROUTE_IDS}; the unit test reads the route tree.
 */
export const SHARED_ROUTE_IDS = [
  '/beep',
  '/discord',
  '/i/$linkId',
  '/llms-full/txt',
  '/llms/txt',
  '/player/$videoId',
]

/**
 * Served on both hosts: `/` (the website's homepage, or the Console's sign-in
 * and dashboard hop), the debug menu, and the embeddable player.
 */
const SHARED_PATH_PREFIXES = ['/debug', '/player']

/**
 * Website pages that render in the Console shell: Init's landing page is
 * `/_public/init` (prerendered, the site's front page in pre-launch mode), its
 * ticket pages are under `_marketing`.
 */
const WEBSITE_PATH_PREFIXES = ['/init']

function hasPathPrefix(path: string, prefixes: readonly string[]): boolean {
  return prefixes.some(
    (prefix) => path === prefix || path.startsWith(`${prefix}/`),
  )
}

function parseOrigin(value: string | undefined): URL | null {
  if (!value) return null
  try {
    const url = new URL(value)
    if (url.protocol !== 'https:' && url.protocol !== 'http:') return null
    return url
  } catch {
    return null
  }
}

/** The split from runtime config, or null when it is off. */
export function readHostSplit(config: {
  consoleOrigin?: string
  websiteOrigin?: string
}): HostSplit | null {
  const consoleUrl = parseOrigin(config.consoleOrigin)
  const websiteUrl = parseOrigin(config.websiteOrigin)
  if (!consoleUrl || !websiteUrl) return null
  // Request hosts are compared without their port, so two ports of one host
  // cannot be told apart.
  if (consoleUrl.hostname === websiteUrl.hostname) return null
  return { consoleOrigin: consoleUrl.origin, websiteOrigin: websiteUrl.origin }
}

function inGroup(routeId: string, group: string): boolean {
  return routeId === group || routeId.startsWith(`${group}/`)
}

function normalizePath(pathname: string): string {
  return pathname.replace(/\/+$/, '') || '/'
}

/**
 * The host a matched route belongs on, from its route IDs, or null when it is
 * served on both (`/`, the shared paths, API and file routes outside the page
 * groups). Route IDs rather than path prefixes, because the groups share first
 * segments: `/education` is a marketing page and `/education/join` a Console
 * one; `/rewind` is the Console's and `/rewind/<card>` the website's.
 */
export function getRouteZone(
  routeIds: readonly string[],
  pathname: string,
): HostZone | null {
  const path = normalizePath(pathname)
  if (path === '/') return null
  if (hasPathPrefix(path, SHARED_PATH_PREFIXES)) return null
  if (hasPathPrefix(path, WEBSITE_PATH_PREFIXES)) return 'website'
  if (
    routeIds.some(
      (id) =>
        CONSOLE_ROUTE_IDS.includes(id) ||
        CONSOLE_ROUTE_GROUPS.some((g) => inGroup(id, g)),
    )
  ) {
    return 'console'
  }
  if (routeIds.some((id) => WEBSITE_ROUTE_GROUPS.some((g) => inGroup(id, g)))) {
    return 'website'
  }
  return null
}

/** True when `host` is the Console host of an active split. */
export function isConsoleHost(split: HostSplit | null, host: string): boolean {
  if (!split) return false
  return normalizeRequestHost(host) === new URL(split.consoleOrigin).hostname
}

/**
 * Where a page request for `zone` on `host` belongs, keeping path and query, or
 * null when it is already on its host (or the split is off).
 */
export function getHostSplitRedirectUrl(
  split: HostSplit | null,
  host: string,
  zone: HostZone | null,
  pathname: string,
  search: string = '',
): string | null {
  if (!split || !zone) return null
  const requestHost = normalizeRequestHost(host)
  const consoleHost = new URL(split.consoleOrigin).hostname
  const websiteHost = new URL(split.websiteOrigin).hostname
  let origin: string | null = null
  if (zone === 'console' && requestHost === websiteHost) {
    origin = split.consoleOrigin
  } else if (zone === 'website' && requestHost === consoleHost) {
    origin = split.websiteOrigin
  }
  if (!origin) return null
  // Assign path and query rather than resolving them, so a path starting with
  // `//` stays on the target host.
  const target = new URL(origin)
  target.pathname = pathname
  target.search = search
  return target.toString()
}
