import { formatDollars } from '@/lib/i18n/currency'
import { translate } from '@/lib/i18n/translate'

/** `$13/mo`, in the active language. */
export function formatDedicatedMonthlyPrice(amountUsd: number): string {
  const rounded = Number.isInteger(amountUsd)
    ? amountUsd.toFixed(0)
    : amountUsd.toFixed(2)
  return `${formatDollars(rounded)}${translate('/mo')}`
}

/** `+$13/mo`, for what an add-on adds to the base price. */
export function formatDedicatedAddonPrice(amountUsd: number): string {
  const price = formatDedicatedMonthlyPrice(Math.max(0, amountUsd))
  return amountUsd <= 0 ? price : `+${price}`
}
