import { memo, type ComponentType, type ReactNode } from 'react'
import { MarketingSiteLink } from '@/components/global/shared/MarketingSiteLink'
import type {
  BoardCategory,
  BoardProduct,
} from '@/components/pages/home/product-variations/useBoardProducts'
import { useCenteredStrip } from '@/components/pages/home/product-variations/useCenteredStrip'
import type { useProductSelection } from '@/components/pages/home/product-variations/useProductSelection'
import { productToneAttrs } from '@/lib/products/theme'
import { cn } from '@/lib/utils'

/** Shared pieces of the homepage product section designs (`HOME_PRODUCTS_TEST`). */

export type GetLinkProps = ReturnType<typeof useProductSelection>['getLinkProps']

export type PaneProps = { product: BoardProduct }

const MemoPane = memo(function MemoPane({
  Pane,
  product,
}: PaneProps & { Pane: ComponentType<PaneProps> }) {
  return <Pane product={product} />
})

/** Every product's visual, mounted once. A hover only flips which one is visible, so nothing loads or fades. */
export function ProductPanes({
  products,
  activeId,
  Pane,
  className,
}: {
  products: BoardProduct[]
  activeId: string
  Pane: ComponentType<PaneProps>
  className?: string
}) {
  return products.map((product) => {
    const isActive = product.id === activeId
    return (
      <div
        key={product.id}
        className={cn('invisible absolute inset-0 data-[active]:visible', className)}
        data-active={isActive ? '' : undefined}
        aria-hidden={isActive ? undefined : true}
        {...productToneAttrs(product.tone)}
      >
        <MemoPane Pane={Pane} product={product} />
      </div>
    )
  })
}

const CHIP =
  'flex h-9 items-center rounded-full px-3 text-[14px] opacity-65 data-[active]:bg-current/10 data-[active]:opacity-100'

/**
 * Phone and tablet navigation for the layouts whose own one needs a wide screen.
 * Colors follow the text color. `switchOnly` chips show a product without
 * linking to its page.
 */
export function ProductChips({
  categories,
  getLinkProps,
  switchOnly = false,
  className,
}: {
  categories: BoardCategory[]
  getLinkProps: GetLinkProps
  switchOnly?: boolean
  className?: string
}) {
  const active = categories
    .flatMap((category) => category.products)
    .find((product) => getLinkProps(product)['data-active'] !== undefined)
  const ref = useCenteredStrip(active?.id)
  return (
    <div
      ref={ref}
      className={cn(
        'flex items-center gap-1 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
        className,
      )}
    >
      {categories.map((category) => (
        <div
          key={category.id}
          role="group"
          aria-label={category.label}
          className="flex shrink-0 items-center gap-1 not-first:ms-3"
        >
          <span className="px-1.5 text-[12px] opacity-50">{category.label}</span>
          {category.products.map((product) =>
            switchOnly ? (
              <button
                key={product.id}
                type="button"
                className={cn(CHIP, 'cursor-pointer')}
                {...getLinkProps(product)}
              >
                {product.title}
              </button>
            ) : (
              <MarketingSiteLink
                key={product.id}
                href={product.href}
                className={cn('link-unstyled', CHIP)}
                {...getLinkProps(product)}
              >
                {product.title}
              </MarketingSiteLink>
            ),
          )}
        </div>
      ))}
    </div>
  )
}

/** Text that is always left to right: code, ids, URLs, numbers. */
export function Mono({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <span dir="ltr" className={cn('font-mono', className)}>
      {children}
    </span>
  )
}

/** A logo from `/icons` in one color: the text's. */
export function MonoLogo({ name, className }: { name: string; className?: string }) {
  const url = `url(/icons/${name}.svg)`
  return (
    <span
      aria-hidden
      className={cn('inline-block size-4 shrink-0 bg-current', className)}
      style={{
        maskImage: url,
        WebkitMaskImage: url,
        maskSize: 'contain',
        WebkitMaskSize: 'contain',
        maskRepeat: 'no-repeat',
        WebkitMaskRepeat: 'no-repeat',
        maskPosition: 'center',
        WebkitMaskPosition: 'center',
      }}
    />
  )
}
