import { lazy, Suspense, type ComponentType } from 'react'
import { ProductBoardSection } from '@/components/pages/home/ProductBoardSection'

/** The challengers of `HOME_PRODUCTS_TEST` by variant id. A guest only downloads their own. */
const DESIGNS: Partial<Record<string, ComponentType>> = {
  corners: lazy(() => import('./product-variations/corners/Corners')),
  stack: lazy(() => import('./product-variations/stack/Stack')),
  spines: lazy(() => import('./product-variations/spines/Spines')),
  anatomy: lazy(() => import('./product-variations/anatomy/Anatomy')),
  terminal: lazy(() => import('./product-variations/terminal/Terminal')),
  phone: lazy(() => import('./product-variations/phone/Phone')),
}

/** The homepage products section in the design this guest's variant names, else the control's board. */
export function HomeProducts({ variant }: { variant: string }) {
  const Design = DESIGNS[variant]
  if (!Design) return <ProductBoardSection />
  return (
    <Suspense fallback={<div className="min-h-[60rem]" />}>
      <Design />
    </Suspense>
  )
}
