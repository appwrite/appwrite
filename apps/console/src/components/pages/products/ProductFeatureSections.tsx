import {
  lazy,
  Suspense,
  type ComponentType,
  type LazyExoticComponent,
} from 'react'
import { ProductFeatureSection } from '@/components/pages/products/ProductFeatureSection'
import type { ProductFeatureContent } from '@/lib/products/features/types'
import { getProductTheme } from '@/lib/products/theme'
import type { ProductId } from '@/lib/products/types'

type ProductFeatureSectionsProps = {
  productId: ProductId
}

type ProductFeatureBundle = {
  features: ProductFeatureContent[]
  visuals?: Record<string, ComponentType>
  companions?: Record<string, ComponentType>
}

const PRODUCT_FEATURE_BUNDLE_LOADERS: Record<
  ProductId,
  () => Promise<ProductFeatureBundle>
> = {
  analytics: async () => {
    const [
      { analyticsProductFeatures },
      { ANALYTICS_FEATURE_VISUALS },
      { AnalyticsPrivacyCatalog },
    ] = await Promise.all([
      import('@/lib/products/features/analytics'),
      import('@/components/pages/products/features/analytics'),
      import('@/components/pages/products/features/analytics/AnalyticsPrivacyCatalog'),
    ])
    return {
      features: analyticsProductFeatures,
      visuals: ANALYTICS_FEATURE_VISUALS,
      companions: { privacy: AnalyticsPrivacyCatalog },
    }
  },
  auth: async () => {
    const [{ authProductFeatures }, { AUTH_FEATURE_VISUALS }] =
      await Promise.all([
        import('@/lib/products/features/auth'),
        import('@/components/pages/products/features/auth'),
      ])
    return { features: authProductFeatures, visuals: AUTH_FEATURE_VISUALS }
  },
  beep: async () => {
    const [
      { beepProductFeatures },
      { BEEP_FEATURE_VISUALS, BEEP_FEATURE_COMPANIONS },
    ] = await Promise.all([
      import('@/lib/products/features/beep'),
      import('@/components/pages/products/features/beep'),
    ])
    return {
      features: beepProductFeatures,
      visuals: BEEP_FEATURE_VISUALS,
      companions: BEEP_FEATURE_COMPANIONS,
    }
  },
  databases: async () => {
    const [
      { databasesProductFeatures },
      { DATABASES_FEATURE_VISUALS },
      { DatabasesEnginesCatalog },
      { DatabasesOrmCatalog },
    ] = await Promise.all([
      import('@/lib/products/features/databases'),
      import('@/components/pages/products/features/databases'),
      import('@/components/pages/products/features/databases/DatabasesEnginesCatalog'),
      import('@/components/pages/products/features/databases/DatabasesOrmCatalog'),
    ])
    return {
      features: databasesProductFeatures,
      visuals: DATABASES_FEATURE_VISUALS,
      companions: {
        engines: DatabasesEnginesCatalog,
        tooling: DatabasesOrmCatalog,
      },
    }
  },
  firewall: async () => {
    const [
      { firewallProductFeatures },
      { FIREWALL_FEATURE_VISUALS },
      { FirewallActionsCatalog },
      { FirewallMonitorSection },
    ] = await Promise.all([
      import('@/lib/products/features/firewall'),
      import('@/components/pages/products/features/firewall'),
      import('@/components/pages/products/features/firewall/FirewallActionsCatalog'),
      import('@/components/pages/products/features/firewall/FirewallMonitorSection'),
    ])
    return {
      features: firewallProductFeatures,
      visuals: FIREWALL_FEATURE_VISUALS,
      companions: {
        actions: FirewallActionsCatalog,
        monitor: FirewallMonitorSection,
      },
    }
  },
  functions: async () => {
    const [{ functionsProductFeatures }, { FUNCTIONS_FEATURE_VISUALS }] =
      await Promise.all([
        import('@/lib/products/features/functions'),
        import('@/components/pages/products/features/functions'),
      ])
    return {
      features: functionsProductFeatures,
      visuals: FUNCTIONS_FEATURE_VISUALS,
    }
  },
  messaging: async () => {
    const [
      { messagingProductFeatures },
      { MESSAGING_FEATURE_VISUALS },
      { MessagingProviderCatalog },
    ] = await Promise.all([
      import('@/lib/products/features/messaging'),
      import('@/components/pages/products/features/messaging'),
      import('@/components/pages/products/features/messaging/MessagingProviderCatalog'),
    ])
    return {
      features: messagingProductFeatures,
      visuals: MESSAGING_FEATURE_VISUALS,
      companions: { providers: MessagingProviderCatalog },
    }
  },
  monitors: async () => {
    const [
      { monitorsProductFeatures },
      { MONITORS_FEATURE_VISUALS, MONITORS_FEATURE_COMPANIONS },
    ] = await Promise.all([
      import('@/lib/products/features/monitors'),
      import('@/components/pages/products/features/monitors'),
    ])
    return {
      features: monitorsProductFeatures,
      visuals: MONITORS_FEATURE_VISUALS,
      companions: MONITORS_FEATURE_COMPANIONS,
    }
  },
  postgres: async () => {
    const [
      { postgresProductFeatures },
      { POSTGRES_FEATURE_VISUALS },
      { DatabasesOrmCatalog },
      { PostgresExtensionsCatalog },
      { PostgresSpecificationsTable },
    ] = await Promise.all([
      import('@/lib/products/features/postgres'),
      import('@/components/pages/products/features/postgres'),
      import('@/components/pages/products/features/databases/DatabasesOrmCatalog'),
      import('@/components/pages/products/features/postgres/PostgresExtensionsCatalog'),
      import('@/components/pages/products/features/postgres/PostgresSpecificationsTable'),
    ])
    return {
      features: postgresProductFeatures,
      visuals: POSTGRES_FEATURE_VISUALS,
      companions: {
        tooling: DatabasesOrmCatalog,
        extensions: PostgresExtensionsCatalog,
        specifications: PostgresSpecificationsTable,
      },
    }
  },
  realtime: async () => {
    const [
      { realtimeProductFeatures },
      { REALTIME_FEATURE_VISUALS },
      { RealtimeChannelCatalog },
    ] = await Promise.all([
      import('@/lib/products/features/realtime'),
      import('@/components/pages/products/features/realtime'),
      import('@/components/pages/products/features/realtime/RealtimeChannelCatalog'),
    ])
    return {
      features: realtimeProductFeatures,
      visuals: REALTIME_FEATURE_VISUALS,
      companions: { channels: RealtimeChannelCatalog },
    }
  },
  reviews: async () => {
    const [
      { reviewsProductFeatures },
      { REVIEWS_FEATURE_VISUALS, REVIEWS_FEATURE_COMPANIONS },
    ] = await Promise.all([
      import('@/lib/products/features/reviews'),
      import('@/components/pages/products/features/reviews'),
    ])
    return {
      features: reviewsProductFeatures,
      visuals: REVIEWS_FEATURE_VISUALS,
      companions: REVIEWS_FEATURE_COMPANIONS,
    }
  },
  sites: async () => {
    const [
      { sitesProductFeatures },
      { SITES_FEATURE_VISUALS },
      { SitesGitProviders },
      { SitesDeployOptions },
      { SitesDomainManagement },
      { SitesNetworkSection },
    ] = await Promise.all([
      import('@/lib/products/features/sites'),
      import('@/components/pages/products/features/sites'),
      import('@/components/pages/products/features/sites/SitesGitProviders'),
      import('@/components/pages/products/features/sites/SitesDeployOptions'),
      import('@/components/pages/products/features/sites/SitesDomainManagement'),
      import('@/components/pages/products/features/sites/SitesNetworkSection'),
    ])
    return {
      features: sitesProductFeatures,
      visuals: SITES_FEATURE_VISUALS,
      companions: {
        'git-previews': SitesGitProviders,
        'deploy-methods': SitesDeployOptions,
        domains: SitesDomainManagement,
        network: SitesNetworkSection,
      },
    }
  },
  storage: async () => {
    const [{ storageProductFeatures }, { STORAGE_FEATURE_VISUALS }] =
      await Promise.all([
        import('@/lib/products/features/storage'),
        import('@/components/pages/products/features/storage'),
      ])
    return {
      features: storageProductFeatures,
      visuals: STORAGE_FEATURE_VISUALS,
    }
  },
  videos: async () => {
    const [
      { videosProductFeatures },
      { VIDEOS_FEATURE_VISUALS },
      { VideosEncodingCatalog },
      { VideosOutputsCatalog },
      { VideosPerformanceCatalog },
    ] = await Promise.all([
      import('@/lib/products/features/videos'),
      import('@/components/pages/products/features/videos'),
      import('@/components/pages/products/features/videos/VideosEncodingCatalog'),
      import('@/components/pages/products/features/videos/VideosOutputsCatalog'),
      import('@/components/pages/products/features/videos/VideosPerformanceCatalog'),
    ])
    return {
      features: videosProductFeatures,
      visuals: VIDEOS_FEATURE_VISUALS,
      companions: {
        encoding: VideosEncodingCatalog,
        outputs: VideosOutputsCatalog,
        performance: VideosPerformanceCatalog,
      },
    }
  },
}

function renderFeatureBundle(
  productId: ProductId,
  bundle: ProductFeatureBundle,
) {
  const { features, visuals, companions } = bundle
  if (!features.length) return null
  const { featureStyle } = getProductTheme(productId)
  let renderedIndex = 0

  return (
    <>
      {features.map((feature) => {
        const Visual = visuals?.[feature.id]
        const Companion = companions?.[feature.id]

        if (!Visual && !Companion && !feature.hideVisual) return null

        return (
          <ProductFeatureSection
            key={feature.id}
            feature={feature}
            index={renderedIndex++}
            featureStyle={featureStyle}
            visual={Visual ? <Visual /> : undefined}
            companion={Companion ? <Companion /> : undefined}
          />
        )
      })}
    </>
  )
}

const resolvedFeatureBundles = new Map<ProductId, ProductFeatureBundle>()
const lazyFeatureSectionCache = new Map<
  ProductId,
  LazyExoticComponent<ComponentType>
>()

/**
 * Preload only the requested product's feature sections before render (called
 * from the route's `beforeLoad`) so SSR and client hydration render
 * synchronously with zero Suspense fallback or layout shift.
 */
export async function preloadProductFeatureSections(
  productId: ProductId,
): Promise<void> {
  if (resolvedFeatureBundles.has(productId)) return
  const bundle = await PRODUCT_FEATURE_BUNDLE_LOADERS[productId]()
  resolvedFeatureBundles.set(productId, bundle)
}

function getLazyFeatureSections(
  productId: ProductId,
): LazyExoticComponent<ComponentType> {
  let LazySections = lazyFeatureSectionCache.get(productId)
  if (!LazySections) {
    LazySections = lazy(async () => {
      const bundle = await PRODUCT_FEATURE_BUNDLE_LOADERS[productId]()
      resolvedFeatureBundles.set(productId, bundle)
      return {
        default: function LoadedProductFeatureSections() {
          return renderFeatureBundle(productId, bundle)
        },
      }
    })
    lazyFeatureSectionCache.set(productId, LazySections)
  }
  return LazySections
}

export function ProductFeatureSections({
  productId,
}: ProductFeatureSectionsProps) {
  const loaded = resolvedFeatureBundles.get(productId)
  if (loaded) {
    return renderFeatureBundle(productId, loaded)
  }

  const Sections = getLazyFeatureSections(productId)
  return (
    <Suspense fallback={null}>
      <Sections />
    </Suspense>
  )
}
