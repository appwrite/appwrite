'use client'

import { ArrowRight } from 'lucide-react'
import { MarketingSectionHeading } from '@/components/pages/marketing/MarketingSections'
import { ProductIconTile } from '@/components/pages/products/_components/ProductTone'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { scrollMarketingMainToTop } from '@/lib/marketing/MarketingScrollToTop'
import { isProductReleased } from '@/lib/products/availability'
import {
  PRODUCT_NAV_CATEGORIES,
  PRODUCT_NAV_REGISTRY,
  PRODUCT_PAGE_EXPLORE_NAV_ITEM_IDS,
  PRODUCT_REGISTRY,
  isObserveAndProtectCategory,
  isProductId,
  type ProductNavCategory,
} from '@/lib/products/registry'
import type { ProductId, ProductNavItemId } from '@/lib/products/types'
import { cn } from '@/lib/utils'
import { useI18n } from '@/lib/i18n'

type ProductExploreSectionProps = {
  /** The product page showing the grid, highlighted in it. Omit outside product pages. */
  currentProductId?: ProductId
  className?: string
}

type ProductNamesCopy = {
  [key in ProductId]: string
}

type ProductNavigationItemsCopy = {
  authTagline: string
  databasesTagline: string
  postgresTagline: string
  storageTagline: string
  functionsTagline: string
  messagingTagline: string
  videosTagline: string
  realtimeTagline: string
  sitesTagline: string
  domainsName: string
  domainsTagline: string
  analyticsTagline: string
  monitorsTagline: string
  beepTagline: string
  firewallName: string
  firewallTagline: string
  reviewsTagline: string
}

type ProductNavigationCategoriesCopy = {
  build: string
  deploy: string
  protect: string
  observeAndProtect: string
}

function getCategoryLabel(
  category: ProductNavCategory,
  categoriesCopy: ProductNavigationCategoriesCopy,
): string {
  if (category.id === 'build') return categoriesCopy.build
  if (category.id === 'deploy') return categoriesCopy.deploy
  if (isObserveAndProtectCategory(category))
    return categoriesCopy.observeAndProtect
  return categoriesCopy.protect
}

function getExploreNavItemName(
  navItemId: ProductNavItemId,
  productNamesCopy: ProductNamesCopy,
  navigationItemsCopy: ProductNavigationItemsCopy,
): string {
  if (navItemId === 'domains') return navigationItemsCopy.domainsName
  if (navItemId === 'firewall') return navigationItemsCopy.firewallName
  if (isProductId(navItemId)) {
    return productNamesCopy[navItemId] ?? PRODUCT_REGISTRY[navItemId].name
  }
  return PRODUCT_NAV_REGISTRY[navItemId].name
}

function getExploreNavItemTagline(
  navItemId: ProductNavItemId,
  navigationItemsCopy: ProductNavigationItemsCopy,
): string {
  const taglineById: Partial<Record<ProductNavItemId, string>> = {
    auth: navigationItemsCopy.authTagline,
    databases: navigationItemsCopy.databasesTagline,
    postgres: navigationItemsCopy.postgresTagline,
    storage: navigationItemsCopy.storageTagline,
    functions: navigationItemsCopy.functionsTagline,
    messaging: navigationItemsCopy.messagingTagline,
    videos: navigationItemsCopy.videosTagline,
    realtime: navigationItemsCopy.realtimeTagline,
    sites: navigationItemsCopy.sitesTagline,
    domains: navigationItemsCopy.domainsTagline,
    analytics: navigationItemsCopy.analyticsTagline,
    monitors: navigationItemsCopy.monitorsTagline,
    beep: navigationItemsCopy.beepTagline,
    firewall: navigationItemsCopy.firewallTagline,
    reviews: navigationItemsCopy.reviewsTagline,
  }
  return taglineById[navItemId] ?? PRODUCT_NAV_REGISTRY[navItemId].tagline
}

function ProductExploreCard({
  navItemId,
  isCurrent,
  productNamesCopy,
  productNavigationItemsCopy,
}: {
  navItemId: ProductNavItemId
  isCurrent: boolean
  productNamesCopy: ProductNamesCopy
  productNavigationItemsCopy: ProductNavigationItemsCopy
}) {
  const navItem = PRODUCT_NAV_REGISTRY[navItemId]
  const Icon = navItem.icon
  const productName = getExploreNavItemName(
    navItemId,
    productNamesCopy,
    productNavigationItemsCopy,
  )
  const productTagline = getExploreNavItemTagline(
    navItemId,
    productNavigationItemsCopy,
  )

  const cardClassName = cn(
    'group relative isolate flex items-start gap-3 overflow-hidden rounded-xl border p-3 text-start transition-[border-color,background-color] duration-300 motion-reduce:transition-none',
    isCurrent
      ? 'border-[rgb(var(--tone-rgb)/0.45)] bg-card/60'
      : 'border-transparent hover:border-[rgb(var(--tone-rgb)/0.45)] hover:bg-card/45 focus-visible:border-[rgb(var(--tone-rgb)/0.45)]',
  )

  return (
    <a
      href={navItem.href}
      aria-current={isCurrent ? 'page' : undefined}
      className={cardClassName}
      onClick={(event) => {
        if (!isCurrent) return
        event.preventDefault()
        scrollMarketingMainToTop('smooth')
      }}
    >
      <span
        className={cn(
          'product-tone-glow pointer-events-none absolute -start-1/3 -top-full -z-10 h-[260%] w-[90%] transition-opacity duration-300',
          isCurrent ? 'opacity-100' : 'opacity-0 group-hover:opacity-100',
        )}
        aria-hidden
      />
      <ProductIconTile icon={Icon} size="sm" />
      <div className="min-w-0 flex-1">
        <span className="block text-[14px] font-semibold leading-5 text-foreground">
          {productName}
        </span>
        <span className="mt-0.5 block text-[13px] leading-5 text-muted-foreground">
          {productTagline}
        </span>
      </div>
      {!isCurrent ? (
        <ArrowRight
          className="mt-0.5 size-4 shrink-0 text-[var(--tone-ink)] opacity-0 transition-[transform,opacity] group-hover:translate-x-0.5 group-hover:opacity-100 group-focus-visible:opacity-100 rtl:-scale-x-100 rtl:group-hover:-translate-x-0.5"
          aria-hidden
        />
      ) : null}
    </a>
  )
}

export function ProductExploreSection({
  currentProductId,
  className,
}: ProductExploreSectionProps) {
  const { catalog } = useI18n()
  const { features } = useConsoleProfile()
  const exploreCopy = catalog.website.products.explore
  const productNamesCopy = catalog.website.products.productNames
  const productNavigationItemsCopy = catalog.website.products.navigation.items
  const categoriesCopy = catalog.website.products.navigation.categories
  const exploreIds = new Set<ProductNavItemId>(
    PRODUCT_PAGE_EXPLORE_NAV_ITEM_IDS.filter(
      (id) =>
        (isProductId(id) && id === currentProductId) ||
        ((id !== 'analytics' || features.analytics) &&
          isProductReleased(id, features)),
    ),
  )
  // Grouped like the Products menu, so a new product grows one column instead of reflowing the grid.
  const categories = PRODUCT_NAV_CATEGORIES.map((category) => ({
    ...category,
    productIds: category.productIds.filter((id) => exploreIds.has(id)),
  })).filter((category) => category.productIds.length > 0)

  return (
    <section
      className={cn('border-t border-border bg-muted/20 py-16 sm:py-20', className)}
    >
      <div className="mx-auto max-w-7xl px-4 sm:px-6">
        <MarketingSectionHeading
          title={exploreCopy.title}
          description={exploreCopy.description}
          size="md"
        />

        <div className="mt-10 grid gap-x-6 gap-y-8 sm:grid-cols-2 lg:grid-cols-4">
          {categories.map((category) => {
            // A long category splits into two columns so the columns stay close in height.
            const isWide = category.productIds.length > 6
            return (
              <div
                key={category.id}
                className={cn('min-w-0', isWide && 'sm:col-span-2')}
              >
                <h3 className="border-b border-border px-3 pb-2.5 text-start text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
                  {getCategoryLabel(category, categoriesCopy)}
                </h3>
                <ul className={cn('mt-2', isWide && 'sm:columns-2 sm:gap-x-6')}>
                  {category.productIds.map((navItemId) => (
                    <li key={navItemId} className="break-inside-avoid pb-1">
                      <ProductExploreCard
                        navItemId={navItemId}
                        isCurrent={
                          isProductId(navItemId) &&
                          navItemId === currentProductId
                        }
                        productNamesCopy={productNamesCopy}
                        productNavigationItemsCopy={productNavigationItemsCopy}
                      />
                    </li>
                  ))}
                </ul>
              </div>
            )
          })}
        </div>
      </div>
    </section>
  )
}
