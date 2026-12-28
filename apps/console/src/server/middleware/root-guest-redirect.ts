import { createMiddleware } from '@tanstack/react-start'
import {
  isRootHomeRequest,
  isRootRedirectPath,
  resolveRootGuestRedirect,
  rootRedirectLocationPath,
} from '@/lib/root-guest-redirect'
import { applyNoIndexResponseHeaders } from '@/lib/seo/indexing'

/**
 * SSR handling for `/`: everyone gets the server-rendered marketing homepage,
 * signed in or not. With marketing off or pre-launch on, production hosts
 * redirect a guest to sign-in or /init, and what is left is a client-only hop
 * to the Console entry (`routes/_marketing/index.tsx`).
 *
 * The response varies by cookie (debug profile, hero test, session), and the
 * hop HTML is noindexed.
 */
export const rootGuestRedirectMiddleware = createMiddleware({
  type: 'request',
}).server(async ({ request, pathname, next }) => {
  const redirect = resolveRootGuestRedirect(request, pathname)
  if (redirect) {
    const headers = new Headers({
      Location: rootRedirectLocationPath(redirect.url),
      Vary: 'Cookie',
      'Cache-Control': 'private, no-store',
    })
    throw new Response(null, { status: redirect.status, headers })
  }

  const result = await next()
  if (!isRootRedirectPath(pathname) || !result.response) {
    return result
  }

  const { response } = result
  const headers = isRootHomeRequest(request)
    ? new Headers(response.headers)
    : applyNoIndexResponseHeaders(response.headers)
  headers.append('Vary', 'Cookie')
  return {
    ...result,
    response: new Response(response.body, {
      status: response.status,
      statusText: response.statusText,
      headers,
    }),
  }
})
