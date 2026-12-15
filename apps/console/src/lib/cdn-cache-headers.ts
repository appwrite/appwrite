/**
 * Bun-safe Cloudflare CDN cache header helpers (no Vite `@/` path aliases).
 *
 * Used by `apps/console/server.ts` and unit-tested directly.
 */
import { classifyAgentUserAgent } from './agent-user-agent.ts'
import {
  MARKETING_PAGE_PATHS,
  normalizeMarketingPath,
} from './marketing/marketing-page-paths.ts'

const PUBLIC_MARKETING_PATH_SET = new Set<string>([
  '/',
  '/init',
  ...MARKETING_PAGE_PATHS,
])

/**
 * Public guest HTML:
 * - Browser (`Cache-Control`): always revalidate (`max-age=0, must-revalidate`)
 *   so browsers pick up deploys as soon as Cloudflare is purged.
 * - Cloudflare edge (`CDN-Cache-Control` / `Cloudflare-CDN-Cache-Control`):
 *   fresh for 5 minutes (`s-maxage=300`), then serve stale up to 1 hour while
 *   refreshing in the background (`stale-while-revalidate=3600`).
 */
export const PUBLIC_HTML_CACHE_HEADERS = {
  'Cache-Control': 'public, max-age=0, must-revalidate',
  'CDN-Cache-Control': 'public, s-maxage=300, stale-while-revalidate=3600',
  'Cloudflare-CDN-Cache-Control':
    'public, s-maxage=300, stale-while-revalidate=3600',
  Vary: 'Accept-Encoding',
} as const

export const PRIVATE_NO_STORE_HEADERS = {
  'Cache-Control': 'private, no-store',
  'CDN-Cache-Control': 'no-store',
  'Cloudflare-CDN-Cache-Control': 'no-store',
} as const

export function isBlogIndexOrPaginationPath(urlPath: string): boolean {
  if (urlPath === '/blog') return true
  if (!urlPath.startsWith('/blog/')) return false
  const segment = urlPath.slice('/blog/'.length)
  if (!segment) return false
  for (let i = 0; i < segment.length; i++) {
    const code = segment.charCodeAt(i)
    if (code < 48 || code > 57) return false
  }
  return true
}

export function isPublicMarketingHtmlPath(pathname: string): boolean {
  const normalized = normalizeMarketingPath(pathname)
  if (PUBLIC_MARKETING_PATH_SET.has(normalized)) return true
  if (normalized === '/docs' || normalized.startsWith('/docs/')) return true
  if (normalized === '/blog' || normalized.startsWith('/blog/')) return true
  if (normalized === '/changelog' || normalized.startsWith('/changelog/')) {
    return true
  }
  if (normalized === '/threads' || normalized.startsWith('/threads/')) {
    return true
  }
  if (normalized.startsWith('/products/')) return true
  if (normalized.startsWith('/alternative-to/')) return true
  if (normalized.startsWith('/integrations/')) return true
  if (normalized.startsWith('/init/')) return true
  return false
}

/**
 * True when the Cookie header carries any Appwrite auth/device cookie
 * (`a_session_*`, including `a_session_console` & `a_session_console_legacy`,
 * and `a_device_*` for operator account switching) or any debug override
 * cookie (`debug_console_profile`, `debug_locale_country`).
 *
 * Intentionally ignores `console_visitor_country` so returning guests still
 * get edge-cached HTML (with `window.__SSR_VISITOR_COUNTRY__ = null`).
 */
export function hasAuthOrDebugCookie(
  cookieHeader: string | null | undefined,
): boolean {
  if (!cookieHeader) return false
  for (const part of cookieHeader.split(';')) {
    const eq = part.indexOf('=')
    if (eq <= 0) continue
    const name = part.slice(0, eq).trim()
    if (!name) continue
    if (
      name.startsWith('a_session_') ||
      name.startsWith('a_device_') ||
      name === 'debug_console_profile' ||
      name === 'debug_locale_country'
    ) {
      return true
    }
  }
  return false
}

export interface PublicHtmlCachePolicyOptions {
  selfHosted: boolean
  preLaunch: boolean
  blogDrafts: boolean
}

/**
 * Public guest marketing/blog/product/docs HTML is visitor-independent when no
 * auth, device, or debug cookies are present and the request is not negotiating
 * Markdown for an AI agent.
 */
export function isPublicCacheableHtmlRequest(
  req: Request,
  status: number,
  options: PublicHtmlCachePolicyOptions,
): boolean {
  if (status !== 200) return false
  if (req.method !== 'GET' && req.method !== 'HEAD') return false
  if (options.selfHosted || options.preLaunch || options.blogDrafts) {
    return false
  }
  if (req.headers.get('authorization')) return false
  if (hasAuthOrDebugCookie(req.headers.get('cookie'))) return false

  const accept = req.headers.get('accept')
  if (accept && accept.toLowerCase().includes('text/markdown')) {
    return false
  }

  let url: URL
  try {
    url = new URL(req.url)
  } catch {
    return false
  }
  const normalized = normalizeMarketingPath(url.pathname)
  if (!isPublicMarketingHtmlPath(normalized)) return false

  // Blog index with dynamic search/category filters stays uncached at the edge.
  if (
    isBlogIndexOrPaginationPath(normalized) &&
    (url.searchParams.has('search') || url.searchParams.has('category'))
  ) {
    return false
  }

  // Never store AI-agent responses in the shared HTML edge cache: agents can
  // receive Markdown variants at HTML URLs (`/` and markdown-twin pages), and
  // Cloudflare does not vary cache keys by User-Agent.
  if (classifyAgentUserAgent(req.headers.get('user-agent')).kind === 'agent') {
    return false
  }

  return true
}

export function getOnDemandStaticCacheHeaders(
  route: string,
  req: Request,
): Record<string, string> {
  if (route.startsWith('/assets/')) {
    return { 'Cache-Control': 'public, max-age=31536000, immutable' }
  }
  if (
    route.startsWith('/images/') ||
    route.startsWith('/icons/') ||
    route.startsWith('/fonts/') ||
    route.startsWith('/videos/')
  ) {
    try {
      if (new URL(req.url).searchParams.has('v')) {
        return { 'Cache-Control': 'public, max-age=31536000, immutable' }
      }
    } catch {
      // Ignore malformed URLs and fall back to the unversioned media TTLs.
    }
    return {
      'Cache-Control': 'public, max-age=3600, stale-while-revalidate=3600',
      'CDN-Cache-Control':
        'public, s-maxage=86400, stale-while-revalidate=3600',
      'Cloudflare-CDN-Cache-Control':
        'public, s-maxage=86400, stale-while-revalidate=3600',
    }
  }
  return { 'Cache-Control': 'public, max-age=3600' }
}
