import { createRouter } from '@tanstack/react-router'
import * as TanstackQuery from './integrations/tanstack-query/root-provider'
import { setupQueryClientRouterIntegration } from './integrations/tanstack-query/ssr-integration'

import { ErrorComponent } from './components/error/Component'
import { NotFound } from './components/error/NotFound'
import { rememberHistorySteps } from '@/lib/analytics'
import {
  scheduleClearStaleChunkReloadGuard,
  tryReloadForStaleChunk,
} from '@/lib/stale-chunk-error'
import {
  reportRouterCaughtError,
  reportUnhandledError,
} from '@/lib/sentry/report-error'
import {
  getDefaultRouterPreload,
  ROUTER_PRELOAD_DELAY_MS,
} from '@/lib/router-preload'
import { parseSearch, stringifySearch } from '@/lib/router-search'
// No default pending component: the root FullscreenLoader (Appwrite logo) is the
// single loader. Showing a router pending UI here caused a dual-loader flash on
// static build (text "Loading data for you" then logo).

type RouteTreeModule = typeof import('./routeTree.gen')

// Deduplicate concurrent routeTree.gen loads during Vite SSR program reload.
// Without this, overlapping imports can resolve before exports are ready and
// createRouter gets routeTree=undefined, which skips buildRouteTree() and
// leaves flatRoutes unset ("flatRoutes is not iterable" on the first request).
let routeTreeModulePromise: Promise<RouteTreeModule> | null = null
let routerPromise: ReturnType<typeof buildRouter> | null = null

function loadRouteTreeModule() {
  if (!routeTreeModulePromise) {
    routeTreeModulePromise = import('./routeTree.gen').then((mod) => {
      if (!mod.routeTree) {
        routeTreeModulePromise = null
        throw new Error(
          'routeTree.gen did not export routeTree. Restart the dev server if this persists.',
        )
      }
      return mod
    })
  }
  return routeTreeModulePromise
}

async function buildRouter() {
  const rqContext = TanstackQuery.getContext()

  // Dynamic import breaks routeTree.gen ↔ router circular dependency (Register
  // augmentation type-imports this module; static import can TDZ under SSR).
  const { routeTree } = await loadRouteTreeModule()

  rememberHistorySteps()
  const router = createRouter({
    routeTree,
    context: { ...rqContext },
    parseSearch,
    stringifySearch,
    defaultPreload: getDefaultRouterPreload(),
    defaultPreloadDelay: ROUTER_PRELOAD_DELAY_MS,
    // Keep the previous page visible while loaders run. A finite pendingMs with
    // defaultPendingComponent: () => null blanks the outlet after 1s on slow
    // navigations (e.g. TablesDB table switches). Wizards that need a pending
    // UI set their own pendingMs + pendingComponent.
    defaultPendingMs: Infinity,
    defaultPendingComponent: () => null,
    // Client-rendered (`ssr: false`) routes present this empty pending state
    // on the first load, and the router's default 500ms minimum then held the
    // whole console back after its data had arrived. The fullscreen loader
    // already covers that moment, so there is nothing to hold on screen.
    defaultPendingMinMs: 0,
    defaultNotFoundComponent: NotFound,
    defaultErrorComponent: ({ error, info, reset }) => (
      <ErrorComponent error={error} info={info} reset={reset} />
    ),
    // Fires when any route CatchBoundary catches - before the error UI mounts.
    // Critical for max-update-depth and other crashes that can break the error page.
    defaultOnCatch: (error, errorInfo) => {
      // A failed route chunk load surfaces here as the rejected import, which
      // names the hashed /assets/ URL, not as an unhandled rejection.
      if (tryReloadForStaleChunk(error)) return
      reportRouterCaughtError(error, errorInfo, {
        source: 'router-defaultOnCatch',
      })
    },
    Wrap: (props: { children: React.ReactNode }) => {
      return (
        <TanstackQuery.Provider {...rqContext}>
          {props.children}
        </TanstackQuery.Provider>
      )
    },
  })

  setupQueryClientRouterIntegration(router, rqContext.queryClient)

  if (!router.isServer) {
    // TanStack Router initializes `_scroll.n = true` and emits `onRendered`
    // once hydration settles, which calls `window.scrollTo({ top: 0, left: 0 })`
    // even when no navigation happened. That snaps users who scrolled (or
    // landed on `#section` / `#:~:text=` fragments) before hydration straight
    // back to the top. Defer TanStack's scroll reset until the first real
    // client-side navigation (leaving `history.scrollRestoration` untouched).
    const normalizePath = (pathname: string) =>
      pathname.replace(/\/+$/, '') || '/'
    let hasClientNavigated = false
    router.subscribe('onBeforeNavigate', (event) => {
      if (!event.fromLocation) return
      const samePath =
        normalizePath(event.fromLocation.pathname) ===
        normalizePath(event.toLocation.pathname)
      if (!samePath || event.hashChanged) {
        hasClientNavigated = true
      }
    })
    router.update({
      ...router.options,
      scrollRestoration: () => hasClientNavigated,
    })

    // Clear only after a successful settle. Clearing on init defeated the
    // one-reload guard and caused infinite reload loops when a route chunk
    // was still missing after the first recovery attempt (MIME text/html).
    scheduleClearStaleChunkReloadGuard()

    const onUnhandledRejection = (event: PromiseRejectionEvent) => {
      if (tryReloadForStaleChunk(event.reason, { event })) {
        event.preventDefault()
        return
      }
      reportUnhandledError(event.reason, 'unhandledrejection')
    }
    const onWindowError = (event: ErrorEvent) => {
      if (tryReloadForStaleChunk(event.error ?? event.message, { event })) {
        event.preventDefault()
        return
      }
      // Ignore ResizeObserver noise and events without a real error payload.
      if (!event.error && !event.message) return
      reportUnhandledError(event.error ?? event.message, 'window.error')
    }
    // Vite dispatches this when a dynamically imported chunk fails to load.
    // Do not reload on the event alone (Firefox cancels intent preloads with
    // the same signal). tryReloadForStaleChunk only reloads after MIME / 404
    // confirmation on a hashed /assets/ URL.
    // Never preventDefault: Vite then resolves the import to `undefined`, and
    // the caller crashes reading its export instead of seeing the load error.
    // A failed CSS dependency therefore fails the import too (Vite's default).
    const onVitePreloadError = (event: Event) => {
      const payload = (event as Event & { payload?: unknown }).payload
      tryReloadForStaleChunk(payload, { event, fromVitePreload: true })
    }
    window.addEventListener('unhandledrejection', onUnhandledRejection)
    window.addEventListener('error', onWindowError, true)
    window.addEventListener('vite:preloadError', onVitePreloadError)
  }

  return router
}

export async function getRouter() {
  // The browser keeps one router for the page lifetime. The server must build a
  // new router and QueryClient on every call. TanStack Start memoizes this
  // function per request, then attaches `serverSsr` and clears it in cleanup.
  // A process-wide router lets concurrent requests overwrite `serverSsr`, so
  // dehydration throws (undefined is not an object, evaluating
  // `routerInstance.serverSsr.dehydrate`) and one request's loader data can
  // land in another response. The route-tree import above stays deduped so
  // Vite SSR reloads still cannot observe `routeTree === undefined`.
  if (typeof document !== 'undefined') {
    if (!routerPromise) {
      routerPromise = buildRouter().catch((error) => {
        routerPromise = null
        throw error
      })
    }
    return routerPromise
  }

  return buildRouter()
}

if (import.meta.hot) {
  import.meta.hot.dispose(() => {
    routeTreeModulePromise = null
    routerPromise = null
  })
}
