import type { ConsoleProfileFeatures } from '@/lib/console-profiles'
import type { ProductNavItemId } from '@/lib/products/types'

export type ProductReleaseFeatures = Pick<
  ConsoleProfileFeatures,
  'zero' | 'beep'
>

/** Whether an unreleased product's marketing page, nav entry, and cards are visible. */
export function isProductReleased(
  id: ProductNavItemId,
  features: ProductReleaseFeatures,
): boolean {
  if (id === 'zero') return features.zero
  if (id === 'beep') return features.beep
  return true
}
