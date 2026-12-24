import { ArrowUpRight } from 'lucide-react'
import { useCallback, useLayoutEffect, useRef } from 'react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import { useBoardProducts } from '@/components/pages/home/product-variations/useBoardProducts'
import { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import { ProductPanes, type PaneProps } from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { Device } from './Device'
import { SCREENS } from './screens'

function ScreenPane({ product }: PaneProps) {
  const Content = SCREENS[product.id]
  return <Content />
}

/**
 * The lineup set like a film's credits under the section's heading, and one
 * phone that travels down the list with the pointer.
 */
export default function Phone() {
  const t = useT()
  const { categories, products, copy } = useBoardProducts()
  const { active, getLinkProps } = useProductSelection(products)
  const listRef = useRef<HTMLDivElement>(null)
  const deviceRef = useRef<HTMLDivElement>(null)
  const pointed = useRef(false)
  const activeId = active?.id

  /** The phone covers its own way in the time the pointer covers the list's, so it never runs out of room. */
  const place = useCallback((y: number) => {
    const list = listRef.current
    const device = deviceRef.current
    if (!list || !device) return
    const way = list.offsetHeight - device.getBoundingClientRect().height
    const share = Math.min(Math.max(y / list.offsetHeight, 0), 1)
    device.style.translate = `0 ${Math.max(way, 0) * share}px`
  }, [])

  // Keyboard and touch have no pointer to follow, so the phone goes to the row.
  useLayoutEffect(() => {
    if (pointed.current) return
    const row = listRef.current?.querySelector<HTMLElement>(`[data-product="${activeId}"]`)
    const top = listRef.current?.getBoundingClientRect().top
    if (row && top !== undefined) {
      const bounds = row.getBoundingClientRect()
      place(bounds.top - top + bounds.height / 2)
    }
  }, [activeId, place])

  if (!active) return null

  return (
    <section className="overflow-hidden bg-background py-14 sm:py-20">
      <div className="mx-auto w-full max-w-[84rem] px-4 sm:px-6">
        <div className="mb-10 lg:mb-14 lg:ps-[13.5rem]">
          <h2 className="font-aeonik-pro text-[38px] leading-[1.05] tracking-[-0.04em] text-balance break-keep text-foreground lg:text-[62px]">
            {copy.headingLineOne} {copy.headingLineTwo}
            <span aria-hidden="true" className="heading-cursor" />
          </h2>
          <p className="mt-4 max-w-[31rem] text-pretty text-[15px] leading-6 text-muted-foreground">
            {copy.description}
          </p>
        </div>

        <div
          ref={listRef}
          className="relative"
          onPointerMove={(event) => {
            pointed.current = event.pointerType === 'mouse'
            if (!pointed.current) return
            place(event.clientY - event.currentTarget.getBoundingClientRect().top)
          }}
          onPointerLeave={() => {
            pointed.current = false
          }}
        >
          <div className="grid gap-7 lg:gap-9">
            {categories.map((category) => (
              <div
                key={category.id}
                role="group"
                aria-label={category.label}
                className="lg:grid lg:grid-cols-[13.5rem_minmax(0,1fr)]"
              >
                <p className="pb-1 text-[14px] leading-6 text-muted-foreground lg:pt-[1.35rem] lg:pe-10 lg:text-end lg:text-[15px]">
                  {category.label}
                </p>
                <div>
                  {category.products.map((product) => (
                    <MarketingSiteLink
                      key={product.id}
                      href={product.href}
                      className="link-unstyled group flex h-11 items-center gap-10 text-foreground/28 outline-none data-[active]:text-foreground lg:h-[4.1rem]"
                      {...getLinkProps(product)}
                    >
                      <span className="font-aeonik-pro text-[30px] leading-none tracking-[-0.04em] whitespace-nowrap lg:w-[21rem] lg:shrink-0 lg:text-[62px] [&:lang(ja)]:text-[min(21px,5.6vw)] lg:[&:lang(ja)]:text-[46px]">
                        {product.title}
                      </span>
                      <span className="hidden max-w-[19rem] text-pretty text-[14px] leading-5 text-muted-foreground xl:group-data-[active]:block">
                        {product.description}
                      </span>
                    </MarketingSiteLink>
                  ))}
                </div>
              </div>
            ))}
          </div>

          <div
            ref={deviceRef}
            aria-hidden
            className="pointer-events-none absolute end-0 top-0 h-[24.75rem] w-[11.9rem] sm:end-6 sm:h-auto sm:w-auto lg:end-10"
          >
            <div className="origin-top-left scale-[0.66] sm:scale-100 rtl:origin-top-right">
              <Device>
                <ProductPanes products={products} activeId={active.id} Pane={ScreenPane} />
              </Device>
            </div>
          </div>
        </div>

        {/* Where there is no room beside the names. */}
        <div className="mt-8 min-h-32 lg:ps-[13.5rem] xl:hidden">
          <p className="min-h-24 text-pretty text-[15px] leading-6 text-foreground sm:min-h-12">
            {active.description}
          </p>
          <MarketingSiteLink
            href={active.href}
            className="link-unstyled mt-2 inline-flex items-center gap-1.5 text-[15px] leading-6 text-foreground"
          >
            {t('Learn more')}
            <ArrowUpRight className="size-4 rtl:-scale-x-100" aria-hidden />
          </MarketingSiteLink>
        </div>
      </div>
    </section>
  )
}
