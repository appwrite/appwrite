import { useRef, useState, type MouseEvent, type PointerEvent } from 'react'
import type {
  BoardProduct,
  BoardProductId,
} from '@/components/pages/home/product-variations/useBoardProducts'

/**
 * The product on the stage. A mouse selects by hovering, a keyboard by
 * focusing. Touch browsers replay a tap as hover, so there the first tap shows
 * the product and the second one opens its page.
 */
export function useProductSelection(products: BoardProduct[]) {
  const [activeId, setActiveId] = useState<BoardProductId | undefined>(
    products[0]?.id,
  )
  const active = products.find((product) => product.id === activeId) ?? products[0]
  const touchedInactive = useRef(false)

  const getLinkProps = (product: BoardProduct) => {
    const isActive = product.id === active?.id
    return {
      'data-product': product.id,
      'data-active': isActive ? '' : undefined,
      'aria-current': isActive ? ('true' as const) : undefined,
      onPointerEnter: (event: PointerEvent<HTMLElement>) => {
        if (event.pointerType === 'mouse') setActiveId(product.id)
      },
      onPointerDown: (event: PointerEvent<HTMLElement>) => {
        touchedInactive.current = event.pointerType !== 'mouse' && !isActive
      },
      onFocus: () => setActiveId(product.id),
      onClick: (event: MouseEvent<HTMLElement>) => {
        if (touchedInactive.current) {
          event.preventDefault()
          touchedInactive.current = false
        }
        setActiveId(product.id)
      },
    }
  }

  return { active, setActiveId, getLinkProps }
}
