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

/**
 * Every plan the Console offers, in the order it shows them. Cloud lists the
 * plans it sells, but the Console reads these by id and never that list, so a
 * plan shows only once it is added here. An organization on any other plan
 * still sees its own.
 */
export const OFFERED_PLAN_IDS = [
  BillingPlanTier.Tier0,
  BillingPlanTier.Start,
  BillingPlanTier.StartAnnual,
  BillingPlanTier.Tier1,
  BillingPlanTier.Tier1Annual,
] as const

/** All valid billing plan tier string values */
export const BILLING_PLAN_TIER_VALUES: readonly string[] =
  Object.values(BillingPlanTier)
