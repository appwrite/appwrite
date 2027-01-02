/**
 * Helpers for organization/project `billingLimits` from Cloud aggregation.
 *
 * Cloud stores percentage-of-plan usage for resources that crossed 100%
 * (see Aggregator::initializePlanResourceMax + TeamAggregation::sendUsageAlerts).
 * `budgetLimit` is a separate paid-plan budget-cap signal (percentage of the
 * configured dollar budget), handled by {@link isBudgetLimitReached}.
 */

import { BillingPlanTier } from '@/lib/constants/billing-plan'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'

/** Resource keys Cloud may put on `billingLimits` when usage >= 100%. */
export const BILLING_LIMIT_RESOURCE_LABELS = {
  bandwidth: 'Bandwidth',
  storage: 'Storage',
  users: 'Users',
  executions: 'Executions',
  GBHours: 'GB-hours',
  imageTransformations: 'Image transformations',
  authPhone: 'Phone auth',
  authEmail: 'Auth emails',
  databasesWrites: 'Database writes',
  databasesReads: 'Database reads',
  screenshotsGenerated: 'Screenshots',
  realtime: 'Realtime connections',
  realtimeMessages: 'Realtime messages',
  reviewCredits: 'Code review credits',
  analyticsEvents: 'Analytics events',
  embeddingsNomicTokens: 'Text embeddings (Nomic)',
  embeddingsMinilmTokens: 'Text embeddings (MiniLM)',
  /** Legacy key still checked by older console tooling */
  documents: 'Documents',
} as const

export type BillingLimitResourceKey = keyof typeof BILLING_LIMIT_RESOURCE_LABELS

const BUDGET_LIMIT_KEY = 'budgetLimit'
const USAGE_LIMIT_THRESHOLD = 100

export type BillingLimitsMap = Record<
  string,
  number | string | null | undefined
>

function toFiniteNumber(value: unknown): number | null {
  if (value == null || value === '') return null
  const n = typeof value === 'number' ? value : Number(value)
  return Number.isFinite(n) ? n : null
}

/** Limits that stop only their own feature, except on Free and Education (see APILimits). */
const FEATURE_PLAN_USAGE_KEYS = new Set([
  'databasesReads',
  'databasesWrites',
  'analyticsEvents',
  'reviewCredits',
  'screenshotsGenerated',
  'embeddingsNomicTokens',
  'embeddingsMinilmTokens',
])

type PlanUsageResource = {
  billingLimits?: BillingLimitsMap | null
  billingPlan?: string | null
}

/**
 * Keys in `billingLimits` (excluding the budget cap) whose value is at or
 * above 100% and suspend the organization's API access. On Free and
 * Education any one of them does; on other plans feature-only limits are
 * left out.
 */
export function getReachedPlanUsageLimitKeys(
  billingLimits: BillingLimitsMap | null | undefined,
  billingPlan?: string | null,
): string[] {
  if (!billingLimits || typeof billingLimits !== 'object') return []
  const suspendsOnAnyLimit =
    billingPlan === BillingPlanTier.Tier0 ||
    getPlanNameFromTier(billingPlan) === 'education'

  return Object.entries(billingLimits)
    .filter(([key, value]) => {
      if (key === BUDGET_LIMIT_KEY) return false
      if (!suspendsOnAnyLimit && FEATURE_PLAN_USAGE_KEYS.has(key)) return false
      const n = toFiniteNumber(value)
      return n != null && n >= USAGE_LIMIT_THRESHOLD
    })
    .map(([key]) => key)
}

/**
 * True when the organization has spent its plan's code review credits on a
 * plan that cannot buy more (Free). New reviews are refused until the cycle
 * resets or the organization upgrades.
 */
export function isReviewCreditsLimitReached(
  billingLimits: BillingLimitsMap | null | undefined,
): boolean {
  const n = toFiniteNumber(billingLimits?.reviewCredits)
  return n != null && n >= USAGE_LIMIT_THRESHOLD
}

/**
 * True when a resource has one or more plan usage limits at or above 100%
 * (free/starter/education overage). Does not include budget-cap blocks.
 */
export function isPlanUsageLimitReached(
  resource: PlanUsageResource | null | undefined,
): boolean {
  return (
    getReachedPlanUsageLimitKeys(resource?.billingLimits, resource?.billingPlan)
      .length > 0
  )
}

/**
 * Current-state plan resources. Usage can drop when the customer deletes
 * data (files, users), so the console must stay reachable.
 */
export const REDUCIBLE_PLAN_USAGE_KEYS = new Set(['storage', 'users'])

/**
 * True when the project should be fully blocked (curtain). Cycle-consumed
 * metrics (GB-hours, bandwidth, executions, …) cannot be undone until reset.
 * Storage and users overage must not lock the project, or customers cannot
 * delete resources to get back under the limit.
 */
export function isProjectLockedByPlanUsage(
  resource: PlanUsageResource | null | undefined,
): boolean {
  return getReachedPlanUsageLimitKeys(
    resource?.billingLimits,
    resource?.billingPlan,
  ).some((key) => !REDUCIBLE_PLAN_USAGE_KEYS.has(key))
}

/**
 * True when a project's own `billingLimits` lock it. Cloud writes these for
 * plans that meter usage per project (Pro, Scale), where overage is billed and
 * only bandwidth suspends the API. Free plans lock through the organization's
 * `billingLimits`, checked with {@link isProjectLockedByPlanUsage}.
 */
export function isProjectLockedByProjectUsage(
  resource:
    | {
        billingLimits?: BillingLimitsMap | null
      }
    | null
    | undefined,
): boolean {
  return getReachedPlanUsageLimitKeys(resource?.billingLimits).includes(
    'bandwidth',
  )
}

/**
 * English recovery sentence after "reached its plan limit for {resource}".
 */
export function getPlanUsageLimitRecoveryCopy(
  billingLimits: BillingLimitsMap | null | undefined,
  billingPlan?: string | null,
): string {
  const keys = getReachedPlanUsageLimitKeys(billingLimits, billingPlan)
  if (keys.length === 1 && keys[0] === 'storage') {
    return '. API access to this project is suspended. Delete files or other stored data to free capacity, or upgrade your plan.'
  }
  if (keys.length === 1 && keys[0] === 'users') {
    return '. API access to this project is suspended. Delete unused users to free capacity, or upgrade your plan.'
  }
  return '. API access to this project is suspended. Upgrade your plan or wait until the end of the billing cycle to restore service.'
}

/**
 * Display label for a Cloud billing-limit resource key, or null if unknown.
 */
export function getBillingLimitResourceLabel(key: string): string | null {
  if (key in BILLING_LIMIT_RESOURCE_LABELS) {
    return BILLING_LIMIT_RESOURCE_LABELS[key as BillingLimitResourceKey]
  }
  return null
}

/**
 * Pick a single recognized resource label for messaging.
 * Returns null when none, multiple, or unrecognized (caller should use generic copy).
 */
export function getSingleRecognizedPlanUsageLimitLabel(
  billingLimits: BillingLimitsMap | null | undefined,
  billingPlan?: string | null,
): string | null {
  const keys = getReachedPlanUsageLimitKeys(billingLimits, billingPlan)
  if (keys.length !== 1) return null
  return getBillingLimitResourceLabel(keys[0]!)
}
