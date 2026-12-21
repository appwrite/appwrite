export type PlanId = 'free' | 'start' | 'pro' | 'enterprise'

export type ComparisonLinkCell = {
  text: string
  href: string
}

export type ComparisonCell = string | true | ComparisonLinkCell

export type ComparisonRow = {
  title: string
  info?: string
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
  prices?: Readonly<Partial<Record<string, number>>>
  pricePrefix?: string
  priceSuffix?: string
  description: string
  features: readonly string[]
  footnote?: string
  /** Short highlight shown under the price (above the fold). */
  callout?: string
  cta: string
  ctaVariant: 'brandCta' | 'outline'
  href: string
  internal: boolean
  popular?: boolean
}
