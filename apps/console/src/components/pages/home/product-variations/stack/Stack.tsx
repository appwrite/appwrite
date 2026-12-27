import { ArrowUpRight } from 'lucide-react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import {
  useBoardProducts,
  type BoardCategoryId,
} from '@/components/pages/home/product-variations/useBoardProducts'
import { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import {
  ProductChips,
  ProductPanes,
  type PaneProps,
} from '@/components/pages/home/product-variations/parts'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { Layers } from './Layers'

/** The caption follows the active layer, so it always sits level with the lifted block. */
const CAPTION_TOP: Record<BoardCategoryId, string> = {
  build: 'top-[2.0625rem]',
  deploy: 'top-[13.6875rem]',
  observe: 'top-[25.3125rem]',
  protect: 'top-[36.9375rem]',
}

function Caption({ product }: PaneProps) {
  const t = useT()
  return (
    <div className={cn('absolute inset-x-0 ps-7', CAPTION_TOP[product.categoryId])}>
      <h3 className="font-aeonik-pro text-[32px] leading-9 tracking-[-0.03em] text-foreground">
        {product.title}
      </h3>
      <p className="mt-3 text-pretty text-[15px] leading-6 text-muted-foreground max-xl:min-h-[4.5rem] max-sm:min-h-24">
        {product.description}
      </p>
      <MarketingSiteLink
        href={product.href}
        className="link-unstyled mt-4 inline-flex items-center gap-1.5 text-[15px] text-foreground hover:text-[var(--brand-cta)]"
      >
        {t('Learn more')}
        <ArrowUpRight className="size-4 rtl:-scale-x-100" aria-hidden />
      </MarketingSiteLink>
    </div>
  )
}

/** The platform as an exploded stack: four plates, one per category, each product a block that lifts out of its layer. */
export default function Stack() {
  const { categories, products, copy } = useBoardProducts()
  const { active, getLinkProps } = useProductSelection(products)
  if (!active) return null

  return (
    <section className="overflow-hidden bg-background py-20 sm:py-28">
      <div className="mx-auto w-full max-w-[84rem] px-4 sm:px-6">
        <div className="max-w-3xl">
          <h2 className="font-aeonik-pro text-[40px] leading-none tracking-[-0.035em] text-balance break-keep text-foreground sm:text-[64px]">
            {copy.headingLineOne} {copy.headingLineTwo}
            <span aria-hidden="true" className="heading-cursor" />
          </h2>
          <p className="mt-5 max-w-xl text-pretty text-[16px] leading-7 text-muted-foreground">
            {copy.description}
          </p>
        </div>

        <ProductChips
          categories={categories}
          getLinkProps={getLinkProps}
          className="-mx-4 mt-8 px-4 text-foreground sm:-mx-6 sm:px-6 xl:hidden"
        />

        <div className="mt-8 grid grid-cols-[minmax(0,1fr)] gap-y-8 xl:mt-14 xl:grid-cols-[minmax(0,1fr)_40rem_17.5rem]">
          <div className="hidden xl:grid xl:h-[46.5rem] xl:grid-rows-4">
            {categories.map((category) => (
              <div
                key={category.id}
                role="group"
                aria-label={category.label}
                className="border-t border-border py-4 xl:py-5"
              >
                <p
                  className={cn(
                    'text-[14px] leading-5',
                    category.id === active.categoryId
                      ? 'text-[var(--brand-cta)]'
                      : 'text-muted-foreground',
                  )}
                >
                  {category.label}
                </p>
                <div className="mt-1.5 flex flex-wrap gap-x-5">
                  {category.products.map((product) => (
                    <MarketingSiteLink
                      key={product.id}
                      href={product.href}
                      className="link-unstyled font-aeonik-pro py-0.5 text-[24px] leading-8 tracking-[-0.02em] text-foreground/40 outline-none hover:text-foreground data-[active]:text-foreground"
                      {...getLinkProps(product)}
                    >
                      {product.title}
                    </MarketingSiteLink>
                  ))}
                </div>
              </div>
            ))}
          </div>

          <div dir="ltr" className="relative mx-auto w-full max-w-[34rem] xl:max-w-none">
            <Layers layers={categories} activeId={active.id} />
          </div>

          <div className="relative min-h-44 xl:min-h-0">
            <ProductPanes
              products={products}
              activeId={active.id}
              Pane={Caption}
              className="max-xl:[&>div]:static max-xl:[&>div]:ps-0"
            />
          </div>
        </div>
      </div>
    </section>
  )
}
