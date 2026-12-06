import type { Models } from '@appwrite.io/console'
import {
  generateMockUsageData,
  type UsageCategory,
} from './data'
import {
  BANDWIDTH_USAGE_CATEGORY,
  buildBandwidthUsageCategoryMetrics,
  DATABASES_USAGE_CATEGORY,
  buildDatabasesUsageCategoryMetrics,
  REALTIME_USAGE_CATEGORY,
  buildRealtimeUsageCategoryMetrics,
  AUTH_USAGE_CATEGORY,
  buildAuthUsageCategoryMetrics,
  COMPUTE_USAGE_CATEGORY,
  buildComputeUsageCategoryMetrics,
  FUNCTIONS_USAGE_CATEGORY,
  buildFunctionsUsageCategoryMetrics,
  SITES_USAGE_CATEGORY,
  buildSitesUsageCategoryMetrics,
  AVATARS_USAGE_CATEGORY,
  buildAvatarsUsageCategoryMetrics,
  MESSAGING_USAGE_CATEGORY,
  buildMessagingUsageCategoryMetrics,
  APPS_USAGE_CATEGORY,
  buildAppsUsageCategoryMetrics,
  WEBHOOKS_USAGE_CATEGORY,
  buildWebhooksUsageCategoryMetrics,
  STORAGE_USAGE_CATEGORY,
  buildStorageUsageCategoryMetrics,
  REQUESTS_USAGE_CATEGORY,
  buildRequestsUsageCategoryMetrics,
  VIDEOS_USAGE_CATEGORY,
  buildVideosUsageCategoryMetrics,
  AI_USAGE_CATEGORY,
  buildAIUsageCategoryMetrics,
} from './usage-live-categories'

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

export type UsageNavGroup = UsageNavGroupConfig & {
  categories: UsageCategory[]
}

export type UsageNavOptions = {
  /** Videos is a flagged product; its category shows only while enabled. */
  videos?: boolean
  /** AI shows only on plans with the AI service; see `planSupportsAI`. */
  ai?: boolean
}

/**
 * TEMPORARY: the AI service is only on some plans for now, which report
 * `supportsAI`. Once AI is on every plan, remove this
 * check with its two callers: the `ai` nav option set in Layout.tsx, and the
 * guard in the usage category route.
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

export function getUsageNavGroups(
  plan: 'free' | 'pro' | 'custom' = 'pro',
  options: UsageNavOptions = {},
): UsageNavGroup[] {
  const categories = getUsageCategories(plan).filter(
    (category) =>
      (category.id !== 'videos' || options.videos === true) &&
      (category.id !== 'ai' || options.ai === true),
  )
  const categoryById = new Map(categories.map((category) => [category.id, category]))

  return USAGE_NAV_GROUPS.map((group) => ({
    ...group,
    categories: group.categoryIds
      .map((categoryId) => categoryById.get(categoryId))
      .filter((category): category is UsageCategory => category != null),
  })).filter((group) => group.categories.length > 0)
}

export function insertBandwidthCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const bandwidthCategory: UsageCategory = {
    ...BANDWIDTH_USAGE_CATEGORY,
    metrics: buildBandwidthUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'bandwidth' ? bandwidthCategory : category,
  )
}

export function insertRequestsCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const requestsCategory: UsageCategory = {
    ...REQUESTS_USAGE_CATEGORY,
    metrics: buildRequestsUsageCategoryMetrics(),
  }

  const bandwidthIndex = categories.findIndex(
    (category) => category.id === 'bandwidth',
  )
  if (bandwidthIndex === -1) {
    return [...categories, requestsCategory]
  }

  return [
    ...categories.slice(0, bandwidthIndex),
    requestsCategory,
    ...categories.slice(bandwidthIndex),
  ]
}

export function insertDatabasesCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const databasesCategory: UsageCategory = {
    ...DATABASES_USAGE_CATEGORY,
    metrics: buildDatabasesUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'databases' ? databasesCategory : category,
  )
}

export function insertRealtimeCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const realtimeCategory: UsageCategory = {
    ...REALTIME_USAGE_CATEGORY,
    metrics: buildRealtimeUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'realtime' ? realtimeCategory : category,
  )
}

export function insertComputeCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const computeCategory: UsageCategory = {
    ...COMPUTE_USAGE_CATEGORY,
    metrics: buildComputeUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'compute' ? computeCategory : category,
  )
}

export function insertFunctionsCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const functionsCategory: UsageCategory = {
    ...FUNCTIONS_USAGE_CATEGORY,
    metrics: buildFunctionsUsageCategoryMetrics(),
  }

  if (categories.some((category) => category.id === 'functions')) {
    return categories.map((category) =>
      category.id === 'functions' ? functionsCategory : category,
    )
  }

  const computeIndex = categories.findIndex(
    (category) => category.id === 'compute',
  )
  if (computeIndex === -1) {
    return [...categories, functionsCategory]
  }

  return [
    ...categories.slice(0, computeIndex + 1),
    functionsCategory,
    ...categories.slice(computeIndex + 1),
  ]
}

export function insertSitesCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const sitesCategory: UsageCategory = {
    ...SITES_USAGE_CATEGORY,
    metrics: buildSitesUsageCategoryMetrics(),
  }

  if (categories.some((category) => category.id === 'sites')) {
    return categories.map((category) =>
      category.id === 'sites' ? sitesCategory : category,
    )
  }

  const functionsIndex = categories.findIndex(
    (category) => category.id === 'functions',
  )
  if (functionsIndex === -1) {
    return [...categories, sitesCategory]
  }

  return [
    ...categories.slice(0, functionsIndex + 1),
    sitesCategory,
    ...categories.slice(functionsIndex + 1),
  ]
}

export function insertAuthCategory(categories: UsageCategory[]): UsageCategory[] {
  const authCategory: UsageCategory = {
    ...AUTH_USAGE_CATEGORY,
    metrics: buildAuthUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'auth' ? authCategory : category,
  )
}

export function insertAvatarsCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const avatarsCategory: UsageCategory = {
    ...AVATARS_USAGE_CATEGORY,
    metrics: buildAvatarsUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'avatars' ? avatarsCategory : category,
  )
}

export function insertMessagingCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const messagingCategory: UsageCategory = {
    ...MESSAGING_USAGE_CATEGORY,
    metrics: buildMessagingUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'messaging' ? messagingCategory : category,
  )
}

export function insertWebhooksCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const webhooksCategory: UsageCategory = {
    ...WEBHOOKS_USAGE_CATEGORY,
    metrics: buildWebhooksUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'webhooks' ? webhooksCategory : category,
  )
}

export function insertStorageCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const storageCategory: UsageCategory = {
    ...STORAGE_USAGE_CATEGORY,
    metrics: buildStorageUsageCategoryMetrics(),
  }

  return categories.map((category) =>
    category.id === 'storage' ? storageCategory : category,
  )
}

export function insertAppsCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const appsCategory: UsageCategory = {
    ...APPS_USAGE_CATEGORY,
    metrics: buildAppsUsageCategoryMetrics(),
  }

  return [
    ...categories.filter((category) => category.id !== 'apps'),
    appsCategory,
  ]
}

export function insertVideosCategory(
  categories: UsageCategory[],
): UsageCategory[] {
  const videosCategory: UsageCategory = {
    ...VIDEOS_USAGE_CATEGORY,
    metrics: buildVideosUsageCategoryMetrics(),
  }

  return [
    ...categories.filter((category) => category.id !== 'videos'),
    videosCategory,
  ]
}

export function insertAICategory(categories: UsageCategory[]): UsageCategory[] {
  const aiCategory: UsageCategory = {
    ...AI_USAGE_CATEGORY,
    metrics: buildAIUsageCategoryMetrics(),
  }

  return [...categories.filter((category) => category.id !== 'ai'), aiCategory]
}

export function getUsageCategories(
  plan: 'free' | 'pro' | 'custom' = 'pro',
): UsageCategory[] {
  const usageData = generateMockUsageData(plan)
  const categories = insertAppsCategory(
    insertVideosCategory(
      insertStorageCategory(
        insertWebhooksCategory(
          insertMessagingCategory(
            insertAvatarsCategory(
              insertAuthCategory(
                insertSitesCategory(
                  insertFunctionsCategory(
                    insertComputeCategory(
                      insertRealtimeCategory(
                        insertDatabasesCategory(
                          insertBandwidthCategory(insertRequestsCategory(usageData.categories)),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  )
  return insertAICategory(categories)
}

export function findUsageCategory(
  categories: UsageCategory[],
  categoryId: string,
): UsageCategory | undefined {
  return categories.find((category) => category.id === categoryId)
}

export function isValidUsageCategory(
  categoryId: string,
  plan: 'free' | 'pro' | 'custom' = 'pro',
): boolean {
  return findUsageCategory(getUsageCategories(plan), categoryId) != null
}

export function getDefaultUsageCategoryId(): string {
  return DEFAULT_USAGE_CATEGORY_ID
}

export function resolveUsageCategoryId(
  categoryId: string | undefined,
  plan: 'free' | 'pro' | 'custom' = 'pro',
): string {
  if (categoryId && isValidUsageCategory(categoryId, plan)) {
    return categoryId
  }

  return DEFAULT_USAGE_CATEGORY_ID
}

/** Read category id from a usage URL (layout route does not include $categoryId in params). */
export function getUsageCategoryIdFromPathname(pathname: string): string | undefined {
  const parts = pathname.split('/').filter(Boolean)
  const usageIndex = parts.findIndex((part) => part === 'usage')
  if (usageIndex < 0) return undefined
  return parts[usageIndex + 1] ?? undefined
}
