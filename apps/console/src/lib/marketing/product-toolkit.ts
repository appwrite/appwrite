import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { isProductReleased } from '@/lib/products/availability'
import {
  getMarketingProductMenuCategories,
  PRODUCT_NAV_REGISTRY,
} from '@/lib/products/registry'
import type { ProductIcon, ProductNavItemId } from '@/lib/products/types'

export type MarketingProductToolkitItem = {
  label: string
  href: string
  icon: ProductIcon
}

function toToolkitItems(ids: readonly ProductNavItemId[]) {
  const features = getActiveProfileFeatures()
  return ids.filter((id) => isProductReleased(id, features)).map((id) => {
    const item = PRODUCT_NAV_REGISTRY[id]
    return { label: item.name, href: item.href, icon: item.icon }
  })
}

function getMarketingProductToolkit() {
  const features = getActiveProfileFeatures()
  const categories = getMarketingProductMenuCategories({
    agent: features.agent,
    analytics: features.analytics,
  })
  const byId = Object.fromEntries(categories.map((c) => [c.id, c.productIds])) as Record<
    'build' | 'deploy' | 'protect',
    readonly ProductNavItemId[]
  >

  return {
    build: toToolkitItems(byId.build ?? []),
    deploy: toToolkitItems(byId.deploy ?? []),
    protect: toToolkitItems(byId.protect ?? []),
  } as const
}

export const marketingProductToolkit = {
  get build() {
    return getMarketingProductToolkit().build
  },
  get deploy() {
    return getMarketingProductToolkit().deploy
  },
  get protect() {
    return getMarketingProductToolkit().protect
  },
} as const satisfies {
  build: readonly MarketingProductToolkitItem[]
  deploy: readonly MarketingProductToolkitItem[]
  protect: readonly MarketingProductToolkitItem[]
}
