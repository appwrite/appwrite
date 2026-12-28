import { createIsomorphicFn } from '@tanstack/react-start'
import { getRequest } from '@tanstack/react-start/server'
import { isLocalDevelopmentHost } from '@/lib/sentry/environment-shared'
import { isRootSessionRequest } from '@/lib/root-guest-redirect'

/** Auth pages that need no account data to paint, so the server can render them. */
const SERVER_RENDERED_AUTH_PATHS = new Set(['/sign-in', '/sign-up'])

/**
 * Whether this auth page request gets server-rendered HTML instead of the
 * empty client shell. Only guests do: a request with a console session cookie
 * is about to be redirected by the client loader, and a rendered form would
 * flash first. Localhost keeps the client shell because the SDK stores the
 * session in `localStorage` there, so the server cannot tell a guest from a
 * signed-in visitor.
 */
export function isServerRenderedAuthRequest(request: Request): boolean {
  let url: URL
  try {
    url = new URL(request.url)
  } catch {
    return false
  }
  const pathname =
    url.pathname.length > 1 && url.pathname.endsWith('/')
      ? url.pathname.slice(0, -1)
      : url.pathname
  if (!SERVER_RENDERED_AUTH_PATHS.has(pathname)) return false
  if (isLocalDevelopmentHost(url.hostname)) return false
  return !isRootSessionRequest(request)
}

/** Server APIs stay inside `.server()` so the client bundle never imports them. */
export const shouldServerRenderAuthPage = createIsomorphicFn()
  .server((): boolean => {
    if (process.env.TSS_PRERENDERING === 'true') return false
    try {
      return isServerRenderedAuthRequest(getRequest())
    } catch {
      return false
    }
  })
  .client((): boolean => false)
