import { ArrowUpRight } from 'lucide-react'
import { useMemo } from 'react'
import { MarketingProductPills } from '@/components/pages/marketing/MarketingProductPills'
import {
  handleProductBentoPointerMove,
  ProductBentoSoftLights,
  ProductBentoSpotlight,
} from '@/components/pages/home/HomeSoftLights'
import { ProductBentoCardLink } from '@/components/pages/home/product-bento/ProductBentoCardLink'
import type { ProductBentoVisualId } from '@/components/pages/home/product-bento/ProductBentoVisual'
import { ProductBentoVisualDeferred } from '@/components/pages/home/product-bento/ProductBentoVisualDeferred'
import { SpriteIcon } from '@/components/ui/sprite-icon'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { useI18n } from '@/lib/i18n'
import { marketingProductToolkit } from '@/lib/marketing/product-toolkit'
import { isProductReleased } from '@/lib/products/availability'
import { isProductNavItemNew } from '@/lib/products/new-badge'
import { PRODUCT_NAV_REGISTRY } from '@/lib/products/registry'
import { cn } from '@/lib/utils'

/**
 * `hero` tiles carry the richest mocks and set a taller band; `third` and
 * `quarter` tiles share a band with their siblings.
 */
type BoardTileSize = 'hero' | 'third' | 'quarter'

type BoardTile = {
  id: ProductBentoVisualId
  size: BoardTileSize
  /** Column span on the 12-column board; at `sm` a wide tile takes both columns. */
  className: string
  /** Lights sit low behind mocks that fill the tile from the bottom. */
  lightsAtBottom?: boolean
  /** Taller visual below `lg`, for stacked mocks that need the room. */
  mobileVisualTall?: boolean
}

/**
 * Five bands of 12 columns, big tiles alternating sides: build, deploy, then
 * observe and protect. Every band fills its row, so the board has no holes on
 * large screens. Below that, two columns pack densely. Zero and Agent live in
 * the hero, and Beep inside Monitors, where its alerts land.
 */
const BOARD: BoardTile[] = [
  { id: 'databases', size: 'hero', className: 'sm:col-span-2 lg:col-span-8', lightsAtBottom: true, mobileVisualTall: true },
  { id: 'auth', size: 'hero', className: 'lg:col-span-4' },

  { id: 'storage', size: 'quarter', className: 'lg:col-span-3' },
  { id: 'functions', size: 'quarter', className: 'lg:col-span-3' },
  { id: 'messaging', size: 'quarter', className: 'lg:col-span-3' },
  { id: 'realtime', size: 'quarter', className: 'lg:col-span-3' },

  { id: 'domains', size: 'hero', className: 'lg:col-span-4' },
  { id: 'sites', size: 'hero', className: 'sm:col-span-2 lg:col-span-8', lightsAtBottom: true },

  { id: 'analytics', size: 'hero', className: 'sm:col-span-2 lg:col-span-8', lightsAtBottom: true },
  { id: 'monitors', size: 'hero', className: 'lg:col-span-4' },

  { id: 'videos', size: 'third', className: 'lg:col-span-4' },
  { id: 'firewall', size: 'third', className: 'lg:col-span-4' },
  { id: 'reviews', size: 'third', className: 'lg:col-span-4' },
]

const TILE_MIN_HEIGHT: Record<BoardTileSize, string> = {
  hero: 'min-h-[400px] lg:min-h-[420px]',
  third: 'min-h-[340px] lg:min-h-[340px]',
  quarter: 'min-h-[340px] lg:min-h-[340px]',
}

const VISUAL_MIN_HEIGHT: Record<BoardTileSize, string> = {
  hero: 'min-h-[240px] lg:min-h-[15rem]',
  third: 'min-h-[200px] lg:min-h-[12rem]',
  quarter: 'min-h-[200px] lg:min-h-[12rem]',
}

type HomeCopy = ReturnType<typeof useI18n>['catalog']['website']['home']

function getTileCopy(homeCopy: HomeCopy, id: ProductBentoVisualId) {
  const copy = { ...homeCopy.productBento, ...homeCopy.productBoard } as Record<
    string,
    string
  >
  return {
    title: copy[`${id}Title`] ?? PRODUCT_NAV_REGISTRY[id].name,
    description: copy[`${id}Description`] ?? PRODUCT_NAV_REGISTRY[id].tagline,
  }
}

/** Homepage products board: the product lineup on one bento, newest ones marked. */
export function ProductBoardSection() {
  const { catalog } = useI18n()
  const homeCopy = catalog.website.home
  const boardCopy = homeCopy.productBoard

  const tiles = useMemo(() => {
    const features = getActiveProfileFeatures()
    return BOARD.filter((tile) => isProductReleased(tile.id, features)).map(
      (tile) => ({
        ...tile,
        ...getTileCopy(homeCopy, tile.id),
        icon: PRODUCT_NAV_REGISTRY[tile.id].icon,
        href: PRODUCT_NAV_REGISTRY[tile.id].href,
        isNew: isProductNavItemNew(tile.id),
      }),
    )
  }, [homeCopy])

  return (
    <section className="bg-background py-16 sm:py-20">
      <div className="mx-auto w-full max-w-[84rem] px-4 sm:px-6">
        <div className="mx-auto max-w-3xl text-center">
          <h2 className="font-aeonik-pro text-[40px] font-normal leading-none tracking-tight text-foreground sm:text-[56px]">
            {boardCopy.headingLineOne}
            <br />
            {boardCopy.headingLineTwo}
            <span aria-hidden="true" className="heading-cursor" />
          </h2>
          <p className="mx-auto mt-5 max-w-2xl text-balance text-[14px] leading-6 text-muted-foreground sm:text-[15px]">
            {boardCopy.description}
          </p>
        </div>

        <MarketingProductPills
          build={marketingProductToolkit.build}
          deploy={marketingProductToolkit.deploy}
          protect={marketingProductToolkit.protect}
          scale={{ href: '#scale' }}
        />

        <div
          className="product-bento-grid mt-10 grid gap-px overflow-hidden rounded-2xl border border-border bg-border shadow-[0_1px_2px_rgba(0,0,0,0.03),0_24px_48px_-24px_rgba(0,0,0,0.12)] sm:grid-flow-row-dense sm:grid-cols-2 lg:grid-cols-12 dark:shadow-[inset_0_1px_0_0_color-mix(in_srgb,var(--foreground)_6%,transparent)]"
          onPointerMove={handleProductBentoPointerMove}
        >
          {tiles.map((tile) => (
            <article
              key={tile.id}
              data-bento-tile
              className={cn(
                'group relative flex cursor-pointer flex-col overflow-hidden bg-background p-5 sm:p-6 lg:p-7',
                tile.className,
                tile.mobileVisualTall ? 'min-h-[540px] lg:min-h-[420px]' : TILE_MIN_HEIGHT[tile.size],
              )}
            >
              <ProductBentoSpotlight />
              <ProductBentoCardLink href={tile.href} title={tile.title} />
              <div className="pointer-events-none relative z-[2] flex min-h-0 flex-1 flex-col">
                <div className="relative z-10 shrink-0 pb-4">
                  <div className="flex items-center gap-2.5">
                    <span className="product-bento-icon">
                      {/* Registry icons include custom SVGs (Zero, Videos, Analytics), so not the lucide sprite. */}
                      <tile.icon
                        className="size-3.5 text-foreground transition-colors duration-300 group-hover:text-[var(--brand-cta)]"
                        aria-hidden
                      />
                    </span>
                    <h3 className="product-bento-title font-aeonik-pro">{tile.title}</h3>
                    {tile.isNew ? (
                      <span className="rounded-full bg-[var(--brand-cta)]/10 px-2 py-0.5 text-[10px] font-medium text-[var(--brand-cta)]">
                        {boardCopy.newLabel}
                      </span>
                    ) : null}
                    <SpriteIcon icon={ArrowUpRight} className="product-bento-arrow" />
                  </div>
                  <p
                    className={cn(
                      'product-bento-description',
                      tile.size === 'hero' ? 'line-clamp-3' : 'line-clamp-2',
                    )}
                  >
                    {tile.description}
                  </p>
                </div>

                <div
                  className={cn(
                    'relative isolate min-h-0 flex-1 overflow-hidden contain-paint [mask-image:linear-gradient(to_bottom,black_calc(100%_-_2.5rem),transparent)]',
                    tile.mobileVisualTall
                      ? 'min-h-[280px] max-lg:min-h-[460px] lg:min-h-[15rem]'
                      : VISUAL_MIN_HEIGHT[tile.size],
                  )}
                  aria-hidden
                >
                  <ProductBentoSoftLights
                    blend
                    placement={tile.lightsAtBottom ? 'bottom' : 'center'}
                  />
                  <div className="absolute inset-0">
                    <ProductBentoVisualDeferred productId={tile.id} />
                  </div>
                </div>
              </div>
            </article>
          ))}
        </div>
      </div>
    </section>
  )
}
