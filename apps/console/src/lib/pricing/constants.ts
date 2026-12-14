import type { PlanId } from './types'

export const CONTACT_ENTERPRISE_URL = '/enterprise'

/** Markdown export of the pricing page for agents and "Copy as Markdown". */
export const PRICING_MD_PATH = '/pricing.md'

export const PRICING_PLAN_COLUMNS: readonly {
  id: PlanId
  label: string
}[] = [
  { id: 'free', label: 'Free' },
  { id: 'pro', label: 'Pro' },
  { id: 'enterprise', label: 'Enterprise' },
]
