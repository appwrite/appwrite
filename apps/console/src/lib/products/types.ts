import type { LucideIcon } from 'lucide-react'
import type { ComponentType, SVGProps } from 'react'
import type { MarketingFaqItem } from '@/components/pages/marketing/MarketingFaqSection'
import type { MarketingStatItem } from '@/components/pages/marketing/MarketingSections'
import type { PricedText } from '@/lib/pricing/priced-text'

export type ProductIcon = LucideIcon | ComponentType<SVGProps<SVGSVGElement>>

export type ProductId =
  | 'auth'
  | 'databases'
  | 'postgres'
  | 'storage'
  | 'functions'
  | 'messaging'
  | 'videos'
  | 'realtime'
  | 'sites'
  | 'analytics'
  | 'monitors'
  | 'beep'
  | 'firewall'
  | 'reviews'

export type ProductGroup = 'build' | 'deploy' | 'protect'

export type ProductNavGroup = ProductGroup

export type ProductNavItemId = ProductId | 'domains' | 'advisor' | 'agent' | 'zero'

export type ProductNavItem = {
  id: ProductNavItemId
  name: string
  group: ProductNavGroup
  href: string
  icon: ProductIcon
  tagline: string
  comingSoon?: boolean
}

export type ProductRegistryItem = {
  id: ProductId
  name: string
  group: ProductGroup
  path: `/products/${ProductId}`
  icon: ProductIcon
  tagline: string
  /** Omitted until the product has published docs. */
  docsPath?: string
}

export type ProductStatItem = Omit<MarketingStatItem, 'value'> & {
  value: string | PricedText
}

export type ProductPageContent = {
  id: ProductId
  metaDescription: string
  /** Browser and Open Graph title without the Appwrite suffix. Falls back to the product name. */
  metaTitle?: string
  hero: {
    title: string
    description: string
    stats?: ProductStatItem[]
  }
  faq: MarketingFaqItem[]
  cta: {
    title: string
    description: string
  }
  /**
   * Store listings for a product that ships as a mobile app. The hero and the
   * closing section lead with them instead of Start building.
   */
  apps?: {
    appStore: string
    googlePlay: string
  }
}
