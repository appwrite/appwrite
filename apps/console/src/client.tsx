// First, before the rest of the bundle runs: the home hero's factory starts
// building (see `early.ts`). Otherwise TanStack Start's default client entry.
import './components/pages/home/factory/early'
// Before React touches the DOM, so a translated page does not crash it.
import './lib/page-translation'
import { StrictMode, startTransition } from 'react'
import { hydrateRoot } from 'react-dom/client'
import { RouterProvider } from '@tanstack/react-router'
import type { AnyRouter } from '@tanstack/react-router'
import { hydrateStart } from '@tanstack/react-start/client'
import { reportRouterCaughtError } from './lib/sentry/report-error'

async function preloadInitialRouteVisuals(): Promise<void> {
  const pathname = window.location.pathname
  if (pathname === '/docs' || pathname.startsWith('/docs/')) {
    const { preloadDocsMarketingSiteLayout } = await import(
      './lib/marketing/MarketingSiteLayout'
    )
    await preloadDocsMarketingSiteLayout()
    return
  }
  if (!pathname.startsWith('/products/')) return
  const slug = pathname.slice('/products/'.length).replace(/\/+$/, '')
  if (!slug || slug.includes('/')) return

  const [
    { isProductId },
    { preloadProductHeroVisuals },
    { preloadProductFeatureSections },
  ] = await Promise.all([
    import('./lib/products/registry'),
    import('./lib/products/hero-visuals-lazy'),
    import('./components/pages/products/ProductFeatureSections'),
  ])
  if (!isProductId(slug)) return
  await Promise.all([
    preloadProductHeroVisuals(slug),
    preloadProductFeatureSections(slug),
  ])
}

/**
 * False when a script the server-rendered page needs failed to load. A lazy
 * route component drops its `preload` once its script has loaded. Pages the
 * client renders have no server page to keep, so they go on to show the error.
 */
function canHydrate(router: AnyRouter, visualsLoaded: boolean): boolean {
  const { matches } = router.state
  if (matches.some((match) => match.ssr === false)) return true
  return (
    visualsLoaded &&
    matches.every(
      (match) =>
        match.status !== 'success' ||
        !router.routesById[match.routeId].options.component?.preload,
    )
  )
}

/**
 * React renders the whole document, so an error while it hydrates removes the
 * page the server sent. Search engines skip scripts and index what is left:
 * Google listed our pages as "Something went wrong!" and "Update available".
 * When a script fails, the server's page stays: readable, with working links.
 */
async function hydrate(): Promise<void> {
  const visualsLoaded = await preloadInitialRouteVisuals().then(
    () => true,
    () => false,
  )
  const router = await hydrateStart()
  if (!canHydrate(router, visualsLoaded)) return

  startTransition(() => {
    hydrateRoot(
      document,
      <StrictMode>
        <RouterProvider router={router} />
      </StrictMode>,
    )
  })
}

hydrate().catch((error: unknown) => {
  reportRouterCaughtError(error, undefined, { source: 'client-entry' })
})
