import type { CurrencyPrices } from '@/lib/billing/currency'
import {
  DEFAULT_BILLING_CURRENCY,
  getPlanPriceIn,
} from '@/lib/billing/currency'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import { cn } from '@/lib/utils'

/** Copy that quotes list prices: `{name}` in `text` is the amount in `prices.name`. */
export type PricedText = {
  text: string
  prices: Readonly<Record<string, CurrencyPrices>>
}

/** Copy with one list price in it, written as `{price}`. */
export function priced(text: string, price: CurrencyPrices): PricedText {
  return { text, prices: { price } }
}

export function isPricedText(value: unknown): value is PricedText {
  return typeof value === 'object' && value !== null && 'prices' in value
}

/** A list price: "$25", "$2.80", "$0.004". Missing currencies read in USD. */
export function formatListPrice(
  prices: CurrencyPrices,
  currency: string = DEFAULT_BILLING_CURRENCY,
): string {
  const { price, currency: listed } = getPlanPriceIn({ prices }, currency)
  return formatCurrency(price, listed, {
    trimWholeAmounts: true,
    // Per-unit prices go below a cent.
    maximumFractionDigits: 4,
  })
}

/** Fills in the amounts, after `translate` so they work in every language. */
export function formatPricedText(
  value: string | PricedText,
  currency: string = DEFAULT_BILLING_CURRENCY,
  translate: (text: string) => string = (text) => text,
): string {
  if (typeof value === 'string') return translate(value)
  return Object.entries(value.prices).reduce(
    (text, [name, prices]) =>
      text.replaceAll(`{${name}}`, formatListPrice(prices, currency)),
    translate(value.text),
  )
}

/**
 * For a price that is on the page before the visitor's currency is known: it
 * keeps its room but does not show until `ready`.
 */
export function getPriceFadeClassName(ready: boolean): string {
  return cn('transition-opacity duration-200', !ready && 'opacity-0')
}
