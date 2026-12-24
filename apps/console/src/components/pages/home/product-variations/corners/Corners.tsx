import { ArrowUpRight } from 'lucide-react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import {
  useBoardProducts,
  type BoardCategory,
  type BoardCategoryId,
} from '@/components/pages/home/product-variations/useBoardProducts'
import { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import {
  ProductChips,
  ProductPanes,
  type GetLinkProps,
  type PaneProps,
} from '@/components/pages/home/product-variations/parts'
import { cn } from '@/lib/utils'
import { ATOMS } from './atoms'

/** One category per corner of the stage. */
const CORNERS: Record<BoardCategoryId, string> = {
  build: 'top-0 start-0',
  deploy: 'top-0 end-0 items-end',
  observe: 'bottom-0 start-0',
  protect: 'bottom-0 end-0 items-end',
}

function Corner({
  category,
  getLinkProps,
}: {
  category: BoardCategory
  getLinkProps: GetLinkProps
}) {
  return (
    <div
      role="group"
      aria-label={category.label}
      className={cn('absolute z-10 flex flex-col', CORNERS[category.id])}
    >
      <span className="pb-2 text-[14px] text-muted-foreground">{category.label}</span>
      {category.products.map((product) => (
        <MarketingSiteLink
          key={product.id}
          href={product.href}
          className="link-unstyled font-aeonik-pro py-1 text-[24px] leading-8 tracking-[-0.02em] text-foreground/35 outline-none hover:text-foreground data-[active]:text-foreground"
          {...getLinkProps(product)}
        >
          {product.title}
        </MarketingSiteLink>
      ))}
    </div>
  )
}

function Specimen({ product }: PaneProps) {
  const Atom = ATOMS[product.id]
  return (
    <div className="flex h-full flex-col items-center justify-center">
      <div
        dir="ltr"
        className="flex h-[27rem] items-center justify-center max-sm:mb-8 sm:h-[26rem] [zoom:0.42] sm:[zoom:0.8] lg:[zoom:0.86] xl:[zoom:1]"
      >
        <Atom />
      </div>
      <div className="flex max-w-md flex-col items-center px-4 text-center">
        <p className="min-h-24 text-pretty text-[15px] leading-6 text-muted-foreground sm:min-h-[4.5rem]">
          {product.description}
        </p>
        <MarketingSiteLink
          href={product.href}
          className="link-unstyled mt-3 inline-flex items-center gap-1.5 text-[15px] text-foreground hover:text-[var(--brand-cta)]"
        >
          {product.title}
          <ArrowUpRight className="size-4 rtl:-scale-x-100" aria-hidden />
        </MarketingSiteLink>
      </div>
    </div>
  )
}

/** A quiet stage: the lineup waits in the four corners, and one oversized piece of the product stands in the middle. */
export default function Corners() {
  const { categories, products, copy } = useBoardProducts()
  const { active, getLinkProps } = useProductSelection(products)
  if (!active) return null

  return (
    <section className="relative isolate overflow-hidden bg-background">
      {/* The two brand lights, each in its own corner. */}
      <div className="pointer-events-none absolute inset-0 -z-10" aria-hidden>
        <div className="absolute -bottom-[38%] -left-[22%] h-[86%] w-[70%] bg-[radial-gradient(ellipse_at_center,rgb(253_54_110/0.2),rgb(253_54_110/0.07)_40%,transparent_70%)] dark:bg-[radial-gradient(ellipse_at_center,rgb(253_54_110/0.26),rgb(253_54_110/0.08)_40%,transparent_70%)]" />
        <div className="absolute -top-[42%] -right-[22%] h-[92%] w-[70%] bg-[radial-gradient(ellipse_at_center,rgb(124_103_254/0.2),rgb(124_103_254/0.07)_40%,transparent_70%)] dark:bg-[radial-gradient(ellipse_at_center,rgb(124_103_254/0.26),rgb(124_103_254/0.08)_40%,transparent_70%)]" />
      </div>

      <div className="px-4 py-14 sm:px-6 lg:px-10 lg:py-12">
        <h2 className="font-aeonik-pro text-center text-[30px] leading-9 tracking-tight text-balance break-keep text-foreground sm:text-[36px] sm:leading-10">
          {copy.headingLineOne} {copy.headingLineTwo}
          <span aria-hidden="true" className="heading-cursor" />
        </h2>

        <ProductChips
          categories={categories}
          getLinkProps={getLinkProps}
          className="-mx-4 mt-8 px-4 text-foreground lg:hidden"
        />

        <div className="relative mt-4 h-[27rem] sm:h-[34rem] lg:-mt-10 lg:h-[46rem]">
          <div className="hidden lg:block">
            {categories.map((category) => (
              <Corner key={category.id} category={category} getLinkProps={getLinkProps} />
            ))}
          </div>
          <ProductPanes products={products} activeId={active.id} Pane={Specimen} />
        </div>
      </div>
    </section>
  )
}
