/** Query parameters that carry a one-time credential in a Console link. */
const CREDENTIAL_PARAMETER = /(?:^|[?&#])(?:secret|token)=/i

/** Nested `redirect=` values are percent-encoded once per hop. */
const MAX_DECODE_DEPTH = 3

/**
 * Decodes each run of escapes on its own, so one malformed escape elsewhere
 * in the URL (`&x=%`) cannot hide an encoded credential.
 */
function decode(text: string): string {
  return text.replace(/(?:%[0-9a-f]{2})+/gi, (escapes) => {
    try {
      return decodeURIComponent(escapes)
    } catch {
      return escapes
    }
  })
}

/**
 * Whether a URL's query or fragment carries a link credential (`secret` or
 * `token`), plain or percent-encoded inside another parameter such as
 * `redirect=`. Third-party pixels read the full page URL, so they must not
 * load while one is present.
 */
export function urlCarriesCredential(url: string): boolean {
  const start = url.search(/[?#]/)
  if (start === -1) return false

  let text = url.slice(start)
  for (let depth = 0; depth <= MAX_DECODE_DEPTH; depth++) {
    if (CREDENTIAL_PARAMETER.test(text)) return true
    const decoded = decode(text)
    if (decoded === text) return false
    text = decoded
  }
  return false
}

/** Whether the current page URL carries a link credential. */
export function pageUrlCarriesCredential(): boolean {
  if (typeof window === 'undefined') return false
  return urlCarriesCredential(window.location.href)
}

/** How often a credential URL is rechecked while a send waits. */
const CREDENTIAL_RECHECK_MS = 1000

/**
 * Resolves once the current page URL carries no link credential: at once
 * when it has none, otherwise after the Console navigates away from it.
 * Await it right before a send that reports the page URL.
 */
export function pageUrlWithoutCredential(): Promise<void> {
  return new Promise((resolve) => {
    if (!pageUrlCarriesCredential()) {
      resolve()
      return
    }
    const timer = window.setInterval(() => {
      if (pageUrlCarriesCredential()) return
      window.clearInterval(timer)
      resolve()
    }, CREDENTIAL_RECHECK_MS)
  })
}
