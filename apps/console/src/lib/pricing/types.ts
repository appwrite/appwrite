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
  price: string
  pricePrefix?: string
  priceSuffix?: string
  /** The plan paid by the year: `price` by the month, `total` for the year. */
  annual?: { price: string; total: string }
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
