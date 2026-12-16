import type { Models } from '@appwrite.io/console'

export const DEFAULT_USAGE_CATEGORY_ID = 'requests'

export type UsageNavGroupId = 'resources' | 'products'

export type UsageNavGroupConfig = {
  id: UsageNavGroupId
  label: string
  categoryIds: readonly string[]
}

/** Sidebar grouping for usage categories. */
export const USAGE_NAV_GROUPS: readonly UsageNavGroupConfig[] = [
  {
    id: 'resources',
    label: 'Resources',
    categoryIds: [
      'requests',
      'bandwidth',
      'compute',
      'realtime',
      'webhooks',
    ],
  },
  {
    id: 'products',
    label: 'Products',
    categoryIds: [
      'auth',
      'apps',
      'databases',
      'storage',
      'functions',
      'messaging',
      'sites',
      'videos',
      'ai',
      'avatars',
    ],
  },
]

const VALID_USAGE_CATEGORY_IDS = new Set(
  USAGE_NAV_GROUPS.flatMap((group) => group.categoryIds),
)

/**
 * TEMPORARY: the AI service is only on some plans for now, which report
 * `supportsAI`. Once AI is on every plan, remove this
 * check with its callers: the `ai` nav option set in Layout.tsx, the guard in
 * the usage category route, and the plan gate of the AI and Gateway pages
 * (shared/AIPlanGate.tsx).
 */
export function planSupportsAI(
  plan: Models.BillingPlan | null | undefined,
): boolean {
  // Read as optional: the Console SDK's plan model does not have the flag yet.
  return (
    (plan as (Models.BillingPlan & { supportsAI?: boolean }) | null | undefined)
      ?.supportsAI === true
  )
}

export function isValidUsageCategoryId(categoryId: string): boolean {
  return VALID_USAGE_CATEGORY_IDS.has(categoryId)
}

export function getDefaultUsageCategoryId(): string {
  return DEFAULT_USAGE_CATEGORY_ID
}

/** Read category id from a usage URL (layout route does not include $categoryId in params). */
export function getUsageCategoryIdFromPathname(
  pathname: string,
): string | undefined {
  const parts = pathname.split('/').filter(Boolean)
  const usageIndex = parts.findIndex((part) => part === 'usage')
  if (usageIndex < 0) return undefined
  return parts[usageIndex + 1] ?? undefined
}
