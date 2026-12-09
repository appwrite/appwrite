import {
  lazy,
  Suspense,
  type ComponentType,
  type LazyExoticComponent,
} from 'react'
import type { ProductId } from '@/lib/products/types'

const LAZY_PRODUCT_HERO_ART: Record<
  ProductId,
  LazyExoticComponent<ComponentType>
> = {
  auth: lazy(() =>
    import('@/components/pages/products/hero-art/AuthHeroArt').then((m) => ({
      default: m.AuthHeroArt,
    })),
  ),
  databases: lazy(() =>
    import('@/components/pages/products/hero-art/DatabasesHeroArt').then(
      (m) => ({ default: m.DatabasesHeroArt }),
    ),
  ),
  postgres: lazy(() =>
    import('@/components/pages/products/hero-art/PostgresHeroArt').then(
      (m) => ({ default: m.PostgresHeroArt }),
    ),
  ),
  storage: lazy(() =>
    import('@/components/pages/products/hero-art/StorageHeroArt').then((m) => ({
      default: m.StorageHeroArt,
    })),
  ),
  functions: lazy(() =>
    import('@/components/pages/products/hero-art/FunctionsHeroArt').then(
      (m) => ({ default: m.FunctionsHeroArt }),
    ),
  ),
  messaging: lazy(() =>
    import('@/components/pages/products/hero-art/MessagingHeroArt').then(
      (m) => ({ default: m.MessagingHeroArt }),
    ),
  ),
  videos: lazy(() =>
    import('@/components/pages/products/hero-art/VideosHeroArt').then((m) => ({
      default: m.VideosHeroArt,
    })),
  ),
  realtime: lazy(() =>
    import('@/components/pages/products/hero-art/RealtimeHeroArt').then(
      (m) => ({ default: m.RealtimeHeroArt }),
    ),
  ),
  sites: lazy(() =>
    import('@/components/pages/products/hero-art/SitesHeroArt').then((m) => ({
      default: m.SitesHeroArt,
    })),
  ),
  analytics: lazy(() =>
    import('@/components/pages/products/hero-art/AnalyticsHeroArt').then(
      (m) => ({ default: m.AnalyticsHeroArt }),
    ),
  ),
  monitors: lazy(() =>
    import('@/components/pages/products/hero-art/MonitorsHeroArt').then(
      (m) => ({ default: m.MonitorsHeroArt }),
    ),
  ),
  beep: lazy(() =>
    import('@/components/pages/products/hero-art/BeepHeroArt').then((m) => ({
      default: m.BeepHeroArt,
    })),
  ),
  firewall: lazy(() =>
    import('@/components/pages/products/hero-art/FirewallHeroArt').then(
      (m) => ({ default: m.FirewallHeroArt }),
    ),
  ),
  reviews: lazy(() =>
    import('@/components/pages/products/hero-art/ReviewsHeroArt').then((m) => ({
      default: m.ReviewsHeroArt,
    })),
  ),
}

const FunctionsHeroRuntimesLazy = lazy(() =>
  import('@/components/pages/products/hero-art/FunctionsHeroRuntimes').then(
    (m) => ({ default: m.FunctionsHeroRuntimes }),
  ),
)

export function getLazyProductHeroArt(productId: ProductId): ComponentType {
  const LazyArt = LAZY_PRODUCT_HERO_ART[productId]
  return function ProductHeroArtSlot() {
    return (
      <Suspense fallback={null}>
        <LazyArt />
      </Suspense>
    )
  }
}

export function getLazyProductHeroScatter(
  productId: ProductId,
): ComponentType | undefined {
  if (productId !== 'functions') return undefined
  return function FunctionsHeroScatterSlot() {
    return (
      <Suspense fallback={null}>
        <FunctionsHeroRuntimesLazy />
      </Suspense>
    )
  }
}
