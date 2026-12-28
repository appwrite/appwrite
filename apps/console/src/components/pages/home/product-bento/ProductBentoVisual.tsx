import type { ComponentType } from 'react'
import { AnalyticsProductVisual } from './AnalyticsProductVisual'
import { AuthProductVisual } from './AuthProductVisual'
import { DatabasesProductVisual } from './DatabasesProductVisual'
import { DomainsProductVisual } from './DomainsProductVisual'
import { FirewallProductVisual } from './FirewallProductVisual'
import { FunctionsProductVisual } from './FunctionsProductVisual'
import { MessagingProductVisual } from './MessagingProductVisual'
import { MonitorsProductVisual } from './MonitorsProductVisual'
import { ProductBentoPlaceholder } from './ProductBentoPlaceholder'
import { RealtimeProductVisual } from './RealtimeProductVisual'
import { ReviewsProductVisual } from './ReviewsProductVisual'
import { SitesProductVisual } from './SitesProductVisual'
import { StorageProductVisual } from './StorageProductVisual'
import { VideosProductVisual } from './VideosProductVisual'

export type ProductBentoVisualId =
  | 'auth'
  | 'databases'
  | 'storage'
  | 'functions'
  | 'sites'
  | 'messaging'
  | 'firewall'
  | 'realtime'
  | 'videos'
  | 'domains'
  | 'analytics'
  | 'monitors'
  | 'reviews'

const PRODUCT_VISUALS: Record<ProductBentoVisualId, ComponentType> = {
  analytics: AnalyticsProductVisual,
  auth: AuthProductVisual,
  databases: DatabasesProductVisual,
  domains: DomainsProductVisual,
  firewall: FirewallProductVisual,
  functions: FunctionsProductVisual,
  messaging: MessagingProductVisual,
  monitors: MonitorsProductVisual,
  realtime: RealtimeProductVisual,
  reviews: ReviewsProductVisual,
  sites: SitesProductVisual,
  storage: StorageProductVisual,
  videos: VideosProductVisual,
}

export function ProductBentoVisual({
  productId,
}: {
  productId: ProductBentoVisualId
}) {
  const Visual = PRODUCT_VISUALS[productId]

  if (Visual) {
    return <Visual />
  }

  return <ProductBentoPlaceholder />
}
