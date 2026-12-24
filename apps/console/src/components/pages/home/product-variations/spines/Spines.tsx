import { ArrowUpRight } from 'lucide-react'
import { memo, useLayoutEffect, useRef, type CSSProperties } from 'react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import {
  useBoardProducts,
  type BoardProduct,
} from '@/components/pages/home/product-variations/useBoardProducts'
import { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import type { GetLinkProps } from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { FLOWS } from './flows'

/**
 * From `lg` up, every product is a full-size panel laid over the one before it,
 * so only its spine shows. Opening one slides the panels after it aside. Nothing
 * is laid out again while they move, and the panel under the pointer can only
 * grow, so what you point at never slips away.
 */
const PANEL =
  'lg:absolute lg:start-[calc(var(--at)*var(--spine))] lg:w-[calc(100%-(var(--count)-1)*var(--spine))] lg:transition-transform lg:duration-[380ms] lg:ease-[cubic-bezier(0.22,1,0.36,1)] lg:motion-reduce:transition-none'
const ASIDE =
  'lg:translate-x-[calc(100%-var(--spine))] lg:rtl:-translate-x-[calc(100%-var(--spine))]'

function at(index: number) {
  return { '--at': index } as CSSProperties
}

/** The open spine: what the product does, as the four things that happen in order. */
const Page = memo(function Page({ product }: { product: BoardProduct }) {
  const t = useT()
  return (
    <span className="hidden h-full flex-col p-7 group-data-[active]/spine:flex max-sm:min-h-[37.25rem] max-[22.4rem]:min-h-[39.5rem] sm:max-lg:min-h-[31.75rem] lg:p-10">
      <span className="flex items-start justify-between gap-6">
        <span className="font-aeonik-pro text-[44px] leading-none tracking-[-0.04em] lg:text-[64px] [&:lang(ja)]:text-[min(36px,9.4vw)] lg:[&:lang(he)]:text-[min(64px,4.4vw)] lg:[&:lang(ja)]:text-[min(60px,3.7vw)]">
          {product.title}
        </span>
        <ArrowUpRight className="mt-1.5 size-9 shrink-0 rtl:-scale-x-100" strokeWidth={1.5} aria-hidden />
      </span>
      <span className="mt-5 max-w-[27rem] text-pretty text-[15px] leading-6 opacity-70">
        {product.description}
      </span>

      <span className="mt-9 flex flex-1 flex-col justify-end">
        {FLOWS[product.id].map((step, index) => (
          <span key={step.title} className="flex gap-5">
            <span className="flex flex-col items-center">
              <span className="flex size-11 shrink-0 items-center justify-center rounded-full border border-background/25">
                <step.icon className="size-[18px]" strokeWidth={1.75} aria-hidden />
              </span>
              {index < 3 ? <span className="w-px flex-1 bg-background/25" /> : null}
            </span>
            <span className={cn('flex flex-col pt-2', index < 3 && 'pb-6')}>
              <span className="text-[17px] leading-6 font-medium tracking-[-0.01em]">
                {t(step.title)}
              </span>
              <span className="text-[14px] leading-5 opacity-65">{t(step.detail)}</span>
            </span>
          </span>
        ))}
      </span>
    </span>
  )
})

function Spine({
  product,
  index,
  isAside,
  getLinkProps,
}: {
  product: BoardProduct
  index: number
  isAside: boolean
  getLinkProps: GetLinkProps
}) {
  return (
    <MarketingSiteLink
      href={product.href}
      aria-label={product.title}
      className={cn(
        'link-unstyled group/spine block min-w-0 border-t border-border bg-background text-foreground outline-none data-[active]:border-transparent data-[active]:bg-foreground data-[active]:text-background lg:top-8 lg:bottom-0 lg:overflow-hidden lg:border-s',
        PANEL,
        isAside && ASIDE,
      )}
      style={at(index)}
      {...getLinkProps(product)}
    >
      <span className="flex items-center gap-4 px-5 py-4 group-data-[active]/spine:hidden lg:h-full lg:w-[calc(var(--spine)-1px)] lg:flex-col lg:justify-between lg:px-0 lg:py-7">
        <product.icon className="size-5 shrink-0 text-muted-foreground lg:order-last" strokeWidth={1.75} aria-hidden />
        <span className="font-aeonik-pro text-[20px] leading-none tracking-[-0.02em] lg:text-[24px] lg:[writing-mode:vertical-rl]">
          {product.title}
        </span>
      </span>
      <Page product={product} />
    </MarketingSiteLink>
  )
}

/** A shelf from edge to edge: thirteen spines, and the one you point at slides open in place. */
export default function Spines() {
  const { categories, products, copy } = useBoardProducts()
  const { active, getLinkProps } = useProductSelection(products)
  const activeId = active?.id

  // On a phone the open page folds away above the next one. The row under the finger stays where it was.
  const tapped = useRef<{ row: HTMLElement; top: number } | null>(null)
  useLayoutEffect(() => {
    const before = tapped.current
    tapped.current = null
    if (!before) return
    const top = before.row.getBoundingClientRect().top - before.top
    window.scrollBy({ top, behavior: 'instant' })
  }, [activeId])

  if (!active) return null
  const activeIndex = products.indexOf(active)

  return (
    <section
      className="overflow-hidden bg-background pt-20 pb-20 [overflow-anchor:none] sm:pt-28 sm:pb-28"
      onPointerUpCapture={(event) => {
        // The finger lifts before the focus and the click that follow a tap, so nothing has moved yet.
        const row = (event.target as HTMLElement).closest<HTMLElement>('[data-product]')
        const opensNext = row && event.pointerType !== 'mouse' && row.dataset.active === undefined
        tapped.current = opensNext ? { row, top: row.getBoundingClientRect().top } : null
      }}
    >
      <div className="mx-auto w-full max-w-[84rem] px-4 text-center sm:px-6">
        <h2 className="font-aeonik-pro text-[44px] leading-[0.95] tracking-[-0.045em] text-foreground sm:text-[88px]">
          {copy.headingLineOne}
          <br />
          {copy.headingLineTwo}
          <span aria-hidden="true" className="heading-cursor" />
        </h2>
        <p className="mx-auto mt-6 max-w-xl text-pretty text-[16px] leading-7 text-muted-foreground">
          {copy.description}
        </p>
      </div>

      {/* Clipped, not hidden: focusing a panel must not scroll the shelf sideways. */}
      <div
        className="relative mt-12 border-b border-border [--spine:max(3.25rem,4.4vw)] sm:mt-16 lg:h-[45rem] lg:overflow-clip"
        style={{ '--count': products.length } as CSSProperties}
      >
        {categories.map((category) => {
          const isOpen = category.id === active.categoryId
          const first = products.indexOf(category.products[0])
          return (
            <div
              key={category.id}
              role="group"
              aria-label={category.label}
            >
              <p
                className={cn(
                  'px-5 pt-8 pb-3 text-[14px] leading-5 whitespace-nowrap lg:pointer-events-none lg:top-0 lg:px-3.5 lg:pt-0',
                  PANEL,
                  first > activeIndex && ASIDE,
                  isOpen ? 'text-[var(--brand-cta)]' : 'text-muted-foreground',
                )}
                style={at(first)}
              >
                {category.label}
              </p>
              {category.products.map((product, position) => (
                <Spine
                  key={product.id}
                  product={product}
                  index={first + position}
                  isAside={first + position > activeIndex}
                  getLinkProps={getLinkProps}
                />
              ))}
            </div>
          )
        })}
      </div>
    </section>
  )
}
