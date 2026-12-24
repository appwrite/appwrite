import { createIsomorphicFn } from '@tanstack/react-start'
import { getRequest } from '@tanstack/react-start/server'
import {
  isRootHomeRequest,
  isRootSessionRequest,
} from '@/lib/root-guest-redirect'

/**
 * Whether `/` should server-render the homepage. Server APIs stay inside
 * `.server()` so the client bundle does not import `@tanstack/react-start/server`.
 */
export const shouldServerRenderRootHome = createIsomorphicFn()
  .server((): boolean => {
    if (process.env.TSS_PRERENDERING === 'true') return false
    try {
      return isRootHomeRequest(getRequest())
    } catch {
      return false
    }
  })
  .client((): boolean => false)

/**
 * Whether the `/` document request carries a console session cookie. The
 * cookie is HttpOnly, so only the server can read it.
 */
export const hasRootSessionCookie = createIsomorphicFn()
  .server((): boolean => {
    try {
      return isRootSessionRequest(getRequest())
    } catch {
      return false
    }
  })
  .client((): boolean => false)
