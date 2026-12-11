// First, before the rest of the bundle runs: the home hero's factory starts
// building (see `early.ts`). Otherwise TanStack Start's default client entry.
import './components/pages/home/factory/early'
// Before React touches the DOM, so a translated page does not crash it.
import './lib/page-translation'
import { StrictMode, startTransition } from 'react'
import { hydrateRoot } from 'react-dom/client'
import { StartClient } from '@tanstack/react-start/client'

async function preloadInitialRouteVisuals(): Promise<void> {
  const pathname = window.location.pathname
  if (pathname === '/docs' || pathname.startsWith('/docs/')) {
    const { preloadDocsMarketingSiteLayout } = await import(
      './lib/marketing/MarketingSiteLayout'
    )
    await preloadDocsMarketingSiteLayout()
    return
  }
  if (pathname === '/' || pathname === '/home' || pathname === '/home1') {
    const { preloadInitOrgPromoBanner } = await import(
      './lib/marketing/MarketingSiteLayout'
    )
    await preloadInitOrgPromoBanner()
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

void preloadInitialRouteVisuals()
  .catch(() => {})
  .finally(() => {
    startTransition(() => {
      hydrateRoot(
        document,
        <StrictMode>
          <StartClient />
        </StrictMode>,
      )
    })
  })
