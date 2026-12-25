import { ArrowUpRight } from 'lucide-react'
import type { CSSProperties } from 'react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import {
  useBoardProducts,
  type BoardCategory,
  type BoardProductId,
} from '@/components/pages/home/product-variations/useBoardProducts'
import { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import {
  ProductChips,
  type GetLinkProps,
} from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { Shop, ShopPhone } from './Shop'

const CANVAS = { width: 1232, height: 640 }

type Region = {
  /** Box on the canvas: x, y, width, height, corner radius. */
  box: readonly [x: number, y: number, width: number, height: number, radius: number]
  story: string
}

/** Which part of the shop each product runs. */
const REGIONS: Record<BoardProductId, Region> = {
  auth: { box: [716, 56, 98, 40, 20], story: 'Paige is signed in, so the shop knows it is Paige.' },
  databases: { box: [329, 518, 484, 34, 10], story: 'Names, prices and stock are rows in a table.' },
  storage: { box: [331, 357, 480, 162, 14], story: 'One upload per print, resized for every screen.' },
  functions: { box: [562, 245, 190, 52, 14], story: 'The button runs your checkout code.' },
  messaging: { box: [118, 505, 198, 82, 22], story: 'A shipped order reaches the phone.' },
  videos: { box: [200, 98, 352, 248, 18], story: 'The film plays as sharp as the connection allows.' },
  realtime: { box: [556, 298, 200, 36, 18], story: 'The count moves as people come and go.' },
  sites: { box: [180, 0, 650, 592, 16], story: 'The shop itself goes live on every push.' },
  domains: { box: [344, 2, 322, 44, 14], story: 'The name was found, bought and secured here.' },
  analytics: { box: [842, 88, 228, 140, 18], story: 'Who came by, and what they bought.' },
  monitors: { box: [842, 224, 228, 122, 18], story: 'If the shop slows down, someone hears about it.' },
  firewall: { box: [842, 342, 228, 128, 18], story: 'Scrapers are turned away at the door.' },
  reviews: { box: [842, 466, 228, 134, 18], story: 'Every change is read before it ships.' },
}

function Labels({
  categories,
  getLinkProps,
  className,
}: {
  categories: BoardCategory[]
  getLinkProps: GetLinkProps
  className?: string
}) {
  return (
    <div className={cn('absolute top-6 flex w-[104px] flex-col gap-7', className)}>
      {categories.map((category) => (
        <div key={category.id} role="group" aria-label={category.label}>
          <p className="h-9 text-[13px] leading-6 text-muted-foreground">{category.label}</p>
          {category.products.map((product) => (
            <MarketingSiteLink
              key={product.id}
              href={product.href}
              className="link-unstyled group/label flex h-9 items-center text-[17px] tracking-[-0.01em] text-foreground/50 outline-none data-[active]:text-foreground"
              {...getLinkProps(product)}
            >
              <span className="-mx-3 rounded-full px-3 py-[3px] leading-6 whitespace-nowrap group-data-[active]/label:shadow-[0_0_0_2px_#fd366e]">
                {product.title}
              </span>
            </MarketingSiteLink>
          ))}
        </div>
      ))}
    </div>
  )
}

/** One shop: point at a product and the part it runs stays lit, in the same outline as the product's name. */
export default function Anatomy() {
  const t = useT()
  const { categories, products, copy } = useBoardProducts()
  const { active, getLinkProps } = useProductSelection(products)
  if (!active) return null

  const region = REGIONS[active.id]
  const [x, y, width, height, radius] = region.box
  // On phones there is no room for labels, so the canvas pans to the active part instead.
  const camera = {
    '--fit': Math.min(1, 343 / width),
    '--pan-x': `${-(x + width / 2)}px`,
    '--pan-y': `${-(y + height / 2)}px`,
  } as CSSProperties

  return (
    <section className="overflow-hidden bg-background py-16 sm:py-24">
      <div className="mx-auto w-full max-w-[84rem] px-4 sm:px-6">
        <h2 className="font-aeonik-pro text-center text-[40px] leading-none tracking-[-0.035em] text-balance break-keep text-foreground sm:text-[64px]">
          {copy.headingLineOne} {copy.headingLineTwo}
          <span aria-hidden="true" className="heading-cursor" />
        </h2>

        <ProductChips
          categories={categories}
          getLinkProps={getLinkProps}
          className="-mx-4 mt-8 px-4 text-foreground lg:hidden"
        />

        <div
          dir="ltr"
          className="relative mt-6 h-[22rem] overflow-hidden max-lg:-mx-4 lg:mt-16 lg:h-auto lg:overflow-visible"
          style={camera}
        >
          <div
            className="absolute top-1/2 left-1/2 max-lg:origin-top-left max-lg:[transform:scale(var(--fit))_translate(var(--pan-x),var(--pan-y))] lg:relative lg:top-0 lg:left-0 lg:mx-auto lg:[zoom:0.78] xl:[zoom:1]"
            style={{ width: CANVAS.width, height: CANVAS.height }}
          >
            <Shop />
            {/* The light: a clear window over the active part, and a veil over everything else. */}
            <div className="pointer-events-none absolute -inset-6 overflow-hidden">
              <div
                className="absolute shadow-[0_0_0_2px_#fd366e,0_0_0_1600px_color-mix(in_srgb,var(--background)_58%,transparent)]"
                style={{ left: x + 24, top: y + 24, width, height, borderRadius: radius }}
              />
            </div>
            {/* The phone lies on the shop, so it only sits under the light when it is the lit part. */}
            {active.id === 'messaging' ? null : <ShopPhone dimmed />}
            <div className="hidden lg:block">
              <Labels
                categories={categories.filter((category) => category.id === 'build')}
                getLinkProps={getLinkProps}
                className="left-0"
              />
              <Labels
                categories={categories.filter((category) => category.id !== 'build')}
                getLinkProps={getLinkProps}
                className="right-0 ps-3"
              />
            </div>
          </div>
        </div>

        <div className="mx-auto mt-10 flex max-w-2xl flex-col items-center text-center lg:mt-14">
          <p className="font-aeonik-pro min-h-[4.5rem] text-[min(28px,7.4vw)] leading-9 tracking-[-0.025em] text-balance [word-break:auto-phrase] text-foreground sm:min-h-0 sm:text-[32px] [&:lang(ja)]:min-h-[6.75rem] [&:lang(ja)]:text-[min(21px,5.6vw)] sm:[&:lang(ja)]:min-h-[4.5rem] sm:[&:lang(ja)]:text-[26px]">
            {t(region.story)}
          </p>
          <p className="mt-3 min-h-24 max-w-lg text-pretty text-[15px] leading-6 text-muted-foreground max-[22.4rem]:min-h-30 sm:min-h-[4.5rem]">
            {active.description}
          </p>
          <MarketingSiteLink
            href={active.href}
            className="link-unstyled mt-3 inline-flex items-center gap-1.5 text-[15px] text-foreground hover:text-[var(--brand-cta)]"
          >
            {active.title}
            <ArrowUpRight className="size-4 rtl:-scale-x-100" aria-hidden />
          </MarketingSiteLink>
        </div>
      </div>
    </section>
  )
}
