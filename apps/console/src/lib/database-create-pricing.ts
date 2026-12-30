import type { Models } from '@appwrite.io/console'
import {
  formatCurrency,
  getCurrencySymbol,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { DEFAULT_BILLING_CURRENCY } from '@/lib/billing/currency'
import { getActiveLanguage } from '@/lib/i18n/active-language'
import { translate } from '@/lib/i18n/translate'
import type { PricedText } from '@/lib/pricing/priced-text'

/** Fraction-of-base-tier rates for dedicated database add-ons. */
export type DedicatedDatabaseCreatePricing = {
  haReplicaRate: number
  pitrRate: number
  haReplicaLabel: string
  pitrLabel: string
}

/** Monthly amounts, in the currency of the specification's price. */
export type DedicatedDatabaseMonthlyCost = {
  base: number
  haReplicas: number
  pitr: number
  total: number
}

// Some Cloud plans include add-on overrides that predate specification pricing.
type DedicatedUsage = Models.UsageBillingPlan &
  Partial<
    Record<
      'dedicatedDbHaReplica' | 'dedicatedDbPitr',
      Pick<Models.AdditionalResource, 'price' | 'name'> | null
    >
  >

export const DEFAULT_HA_REPLICA_RATE = 1
export const DEFAULT_PITR_RATE = 0.2

/** Resolve HA replica and PITR pricing multipliers from org plan (preferred) or API spec pricing. */
export function getDedicatedDatabaseCreatePricing(
  plan: Models.BillingPlan | null | undefined,
  apiPricing:
    | Pick<Models.DedicatedDatabaseSpecification, 'replicaRate' | 'pitrRate'>
    | null
    | undefined,
): DedicatedDatabaseCreatePricing {
  const usage: DedicatedUsage | null | undefined = plan?.usage

  const haReplicaRate =
    usage?.dedicatedDbHaReplica?.price ??
    apiPricing?.replicaRate ??
    DEFAULT_HA_REPLICA_RATE

  const pitrRate =
    usage?.dedicatedDbPitr?.price ??
    apiPricing?.pitrRate ??
    DEFAULT_PITR_RATE

  return {
    haReplicaRate,
    pitrRate,
    haReplicaLabel:
      usage?.dedicatedDbHaReplica?.name?.trim() || 'HA replicas',
    pitrLabel: usage?.dedicatedDbPitr?.name?.trim() || 'Point-in-time recovery',
  }
}

export function calculateDedicatedDatabaseMonthlyCost(params: {
  basePrice: number
  replicaCount: number
  pitrEnabled: boolean
  pricing: DedicatedDatabaseCreatePricing
}): DedicatedDatabaseMonthlyCost {
  const base = Math.max(0, params.basePrice)
  const haReplicas =
    base * params.pricing.haReplicaRate * Math.max(0, params.replicaCount)
  const pitr = params.pitrEnabled ? base * params.pricing.pitrRate : 0

  return {
    base,
    haReplicas,
    pitr,
    total: base + haReplicas + pitr,
  }
}

/** The compute credit paid plans include every month. */
export const DATABASE_COMPUTE_CREDITS_NOTE: PricedText = {
  text: '{credit} of compute credits for database usage included every month.',
  prices: { credit: { USD: 10, GBP: 8, EUR: 9 } },
}

/** The currency of a specification's amounts; the pinned Console SDK does not type it yet. */
export function getSpecificationCurrency(
  specification: object | null | undefined,
): string {
  return (
    (specification as { currency?: string } | null | undefined)?.currency ||
    DEFAULT_BILLING_CURRENCY
  )
}

/** `$13/mo`, in the active language. */
export function formatDedicatedMonthlyPrice(
  amount: number,
  currency: string,
): string {
  if (getActiveLanguage() === 'pt-br') {
    const price = formatCurrency(amount, currency, { trimWholeAmounts: true })
    return `${price}${translate('/mo')}`
  }
  const rounded = Number.isInteger(amount)
    ? amount.toFixed(0)
    : amount.toFixed(2)
  return `${getCurrencySymbol(currency)}${rounded}${translate('/mo')}`
}

export function formatDedicatedAddonPrice(
  amount: number,
  currency: string,
): string {
  if (amount <= 0) return formatDedicatedMonthlyPrice(0, currency)
  return `+${formatDedicatedMonthlyPrice(amount, currency)}`
}

export const MAX_DEDICATED_DB_HA_REPLICA_COUNT = 5

export const DEFAULT_DEDICATED_DB_HA_REPLICA_COUNT = 2

export const DEDICATED_DB_HA_REPLICA_OPTIONS = [
  {
    count: 0,
    label: 'None',
    description:
      'Primary instance only. Suitable for development and workloads that can tolerate brief downtime.',
  },
  {
    count: 1,
    label: '1 replica',
    description:
      'One read replica to offload queries and reduce recovery time if the primary fails.',
  },
  {
    count: 2,
    label: '2 replicas',
    description:
      'Two read replicas for higher throughput and smoother operation during maintenance.',
  },
  {
    count: 3,
    label: '3 replicas',
    description:
      'Three read replicas for production workloads with sustained read demand.',
  },
  {
    count: 4,
    label: '4 replicas',
    description:
      'Four read replicas for large-scale read traffic and increased failover capacity.',
  },
  {
    count: 5,
    label: '5 replicas',
    description:
      'Maximum self-serve replica count for high-traffic production environments.',
  },
] as const
