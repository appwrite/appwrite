/**
 * Paths that must not appear in Google Search (console, auth, internal). They
 * are served with a `noindex` header and robots meta tag.
 *
 * Most are also `Disallow` rules in {@link getProductionRobotsTxt}. The
 * Console entry and the OAuth2 pages are deliberately not: a crawler only
 * honors `noindex` on a page it may fetch, and a path it may not fetch can
 * still be listed from a link elsewhere.
 */

const NON_INDEXABLE_EXACT_PATHS = new Set([
  '/console',
  '/sign-in',
  '/sign-up',
  '/sign-out',
  '/recovery',
  '/reset',
  '/join',
  '/mfa',
  '/verify-email',
  '/comps',
])

const NON_INDEXABLE_PREFIXES = [
  '/projects/',
  '/organizations/',
  '/account/',
  // Consent and device authorization of the OAuth2 server.
  '/oauth2/',
  '/debug/',
  '/_protected/',
] as const

function normalizePathname(pathname: string): string {
  return pathname.replace(/\/+$/, '') || '/'
}

export function isSearchNonIndexablePath(pathname: string): boolean {
  const normalized = normalizePathname(pathname)
  if (NON_INDEXABLE_EXACT_PATHS.has(normalized)) return true
  return NON_INDEXABLE_PREFIXES.some((prefix) => normalized.startsWith(prefix))
}
