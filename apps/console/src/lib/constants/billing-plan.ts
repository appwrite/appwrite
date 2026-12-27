/**
 * Billing plan tier values used by the Appwrite Console API.
 * Replaces the removed BillingPlan enum from @appwrite.io/console.
 */
export const BillingPlanTier = {
  Tier0: 'tier-0',
  /** Regional Start plan (see START_PLAN_ELIGIBLE_COUNTRIES). Must be matched before `tier-1`. */
  Start: 'tier-1-1',
  /** Start paid by the year (see src/lib/billing/annual-plans.ts). */
  StartAnnual: 'tier-1-1-annual',
  Tier1: 'tier-1',
  /** Pro paid by the year (see src/lib/billing/annual-plans.ts). */
  Tier1Annual: 'tier-1-annual',
  Tier2: 'tier-2',
} as const

export type BillingPlanTier =
  (typeof BillingPlanTier)[keyof typeof BillingPlanTier]

/** All valid billing plan tier string values */
export const BILLING_PLAN_TIER_VALUES: readonly string[] =
  Object.values(BillingPlanTier)
