import {
  lazy,
  Suspense,
  type ComponentType,
  type LazyExoticComponent,
} from 'react'
import type { ProductId } from '@/lib/products/types'

const PRODUCT_HERO_ART_LOADERS: Record<ProductId, () => Promise<ComponentType>> =
  {
    auth: () =>
      import('@/components/pages/products/hero-art/AuthHeroArt').then(
        (m) => m.AuthHeroArt,
      ),
    databases: () =>
      import('@/components/pages/products/hero-art/DatabasesHeroArt').then(
        (m) => m.DatabasesHeroArt,
      ),
    postgres: () =>
      import('@/components/pages/products/hero-art/PostgresHeroArt').then(
        (m) => m.PostgresHeroArt,
      ),
    storage: () =>
      import('@/components/pages/products/hero-art/StorageHeroArt').then(
        (m) => m.StorageHeroArt,
      ),
    functions: () =>
      import('@/components/pages/products/hero-art/FunctionsHeroArt').then(
        (m) => m.FunctionsHeroArt,
      ),
    messaging: () =>
      import('@/components/pages/products/hero-art/MessagingHeroArt').then(
        (m) => m.MessagingHeroArt,
      ),
    videos: () =>
      import('@/components/pages/products/hero-art/VideosHeroArt').then(
        (m) => m.VideosHeroArt,
      ),
    realtime: () =>
      import('@/components/pages/products/hero-art/RealtimeHeroArt').then(
        (m) => m.RealtimeHeroArt,
      ),
    sites: () =>
      import('@/components/pages/products/hero-art/SitesHeroArt').then(
        (m) => m.SitesHeroArt,
      ),
    analytics: () =>
      import('@/components/pages/products/hero-art/AnalyticsHeroArt').then(
        (m) => m.AnalyticsHeroArt,
      ),
    monitors: () =>
      import('@/components/pages/products/hero-art/MonitorsHeroArt').then(
        (m) => m.MonitorsHeroArt,
      ),
    beep: () =>
      import('@/components/pages/products/hero-art/BeepHeroArt').then(
        (m) => m.BeepHeroArt,
      ),
    firewall: () =>
      import('@/components/pages/products/hero-art/FirewallHeroArt').then(
        (m) => m.FirewallHeroArt,
      ),
    reviews: () =>
      import('@/components/pages/products/hero-art/ReviewsHeroArt').then(
        (m) => m.ReviewsHeroArt,
      ),
  }

const loadFunctionsHeroRuntimes = () =>
  import('@/components/pages/products/hero-art/FunctionsHeroRuntimes').then(
    (m) => m.FunctionsHeroRuntimes,
  )

const resolvedHeroArt = new Map<ProductId, ComponentType>()
let resolvedFunctionsHeroRuntimes: ComponentType | undefined

const lazyArtCache = new Map<ProductId, LazyExoticComponent<ComponentType>>()
let lazyFunctionsHeroRuntimes: LazyExoticComponent<ComponentType> | undefined

/**
 * Preload only the requested product's hero artwork before render (called from
 * the route's `beforeLoad`) so SSR and client hydration render synchronously
 * with zero Suspense fallback or layout shift while keeping all other products
 * code-split out of the bundle.
 */
export async function preloadProductHeroVisuals(
  productId: ProductId,
): Promise<void> {
  const tasks: Promise<unknown>[] = []
  if (!resolvedHeroArt.has(productId)) {
    tasks.push(
      PRODUCT_HERO_ART_LOADERS[productId]().then((Comp) => {
        resolvedHeroArt.set(productId, Comp)
      }),
    )
  }
  if (productId === 'functions' && !resolvedFunctionsHeroRuntimes) {
    tasks.push(
      loadFunctionsHeroRuntimes().then((Comp) => {
        resolvedFunctionsHeroRuntimes = Comp
      }),
    )
  }
  if (tasks.length > 0) {
    await Promise.all(tasks)
  }
}

export function getLazyProductHeroArt(productId: ProductId): ComponentType {
  const loaded = resolvedHeroArt.get(productId)
  if (loaded) return loaded

  let LazyArt = lazyArtCache.get(productId)
  if (!LazyArt) {
    LazyArt = lazy(() =>
      PRODUCT_HERO_ART_LOADERS[productId]().then((Comp) => {
        resolvedHeroArt.set(productId, Comp)
        return { default: Comp }
      }),
    )
    lazyArtCache.set(productId, LazyArt)
  }
  const ArtComponent = LazyArt
  return function ProductHeroArtSlot() {
    return (
      <Suspense fallback={null}>
        <ArtComponent />
      </Suspense>
    )
  }
}

export function getLazyProductHeroScatter(
  productId: ProductId,
): ComponentType | undefined {
  if (productId !== 'functions') return undefined
  if (resolvedFunctionsHeroRuntimes) return resolvedFunctionsHeroRuntimes

  if (!lazyFunctionsHeroRuntimes) {
    lazyFunctionsHeroRuntimes = lazy(() =>
      loadFunctionsHeroRuntimes().then((Comp) => {
        resolvedFunctionsHeroRuntimes = Comp
        return { default: Comp }
      }),
    )
  }
  const ScatterComponent = lazyFunctionsHeroRuntimes
  return function FunctionsHeroScatterSlot() {
    return (
      <Suspense fallback={null}>
        <ScatterComponent />
      </Suspense>
    )
  }
}
