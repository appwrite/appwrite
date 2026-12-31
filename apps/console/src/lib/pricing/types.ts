import type { CurrencyPrices } from '@/lib/billing/currency'
import type { PricedText } from './priced-text'

export type PlanId = 'free' | 'start' | 'pro' | 'enterprise'

export type ComparisonLinkCell = {
  text: string
  href: string
}

export type ComparisonCell = string | true | ComparisonLinkCell | PricedText

export type ComparisonRow = {
  title: string
  info?: string | PricedText
  free: ComparisonCell
  start?: ComparisonCell
  pro: ComparisonCell
  enterprise: ComparisonCell
}

export type ComparisonTable = {
  title: string
  rows: ComparisonRow[]
}

export type PricingPlan = {
  id: PlanId
  name: string
  /** Shown in place of a price when the plan has none ("Custom"). */
  price?: string
  /** Monthly price by currency code; a currency missing here is not offered. */
  prices?: CurrencyPrices
  pricePrefix?: string
  priceSuffix?: string
  /** Price of a whole year paid at once, by currency code. */
  annualPrices?: CurrencyPrices
  description: string
  features: readonly string[]
  footnote?: string
  /** Short highlight shown under the price (above the fold). */
  callout?: string | PricedText
  cta: string
  ctaVariant: 'brandCta' | 'outline'
  href: string
  internal: boolean
  popular?: boolean
}
