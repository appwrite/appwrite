import { createRouter, type AnyRouter } from '@tanstack/react-router'
import { routeTree } from './routeTree.gen'

export function getRouter() {
  const router = createRouter({
    routeTree,
    scrollRestoration: true,
    defaultPreload: 'intent',
  })
  if (typeof window !== 'undefined') followDeploys(router)
  return router
}

/**
 * Moves the tab onto a newer build once one is live. A deploy replaces the build this tab loaded, so the chunks it
 * has not fetched yet (a page, or the data a page reads) are gone, and Sites answers for them with a page, which no
 * browser runs as a module (Vite reports it as `vite:preloadError`). A navigation that fails that way reloads, and
 * its URL is already the page it was going to. A preload (a hovered link) that fails leaves the page alone and makes
 * the next navigation a full page load instead.
 */
function followDeploys(router: AnyRouter) {
  let stale = false
  window.addEventListener('vite:preloadError', () => {
    stale = true
    if (router.state.status === 'pending' && !reloaded(window.location.href)) window.location.reload()
  })
  router.subscribe('onBeforeNavigate', ({ toLocation }) => {
    if (stale) window.location.assign(toLocation.href)
  })
}

/**
 * Whether this tab reloaded this page for a missing chunk in the last few seconds, noting this reload otherwise: a
 * chunk the newest build lacks too would reload forever. Without session storage, it never reloads.
 */
function reloaded(href: string): boolean {
  const key = 'utopia-docs:reload'
  try {
    const last = JSON.parse(sessionStorage.getItem(key) ?? 'null') as { href: string; at: number } | null
    if (last && last.href === href && Date.now() - last.at < 10_000) return true
    sessionStorage.setItem(key, JSON.stringify({ href, at: Date.now() }))
    return false
  } catch {
    return true
  }
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof getRouter>
  }
}
