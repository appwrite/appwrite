import type { BillingProjectResourceFormat } from './project-breakdown-resources'

/** Share of a plan limit, in percent, from which a resource is approaching it. */
export const USAGE_LIMIT_APPROACHING_PERCENTAGE = 80

export type UsageLimitStatus = 'ok' | 'approaching' | 'reached'

/** One metered resource and its plan limit, as the billing usage builders return it. */
export type UsageLimitSource = {
  resourceId: string
  name: string
  usage: number
  limit: number | null
  formatType: BillingProjectResourceFormat
  showLimit?: boolean
  requiresUpgrade?: boolean
}

export type UsageLimit = {
  resourceId: string
  name: string
  usage: number
  limit: number
  /** Usage as a share of the limit, in percent and not capped (120 when 20% over). */
  percentage: number
  formatType: BillingProjectResourceFormat
  status: UsageLimitStatus
}

export function getUsageLimitStatus(percentage: number): UsageLimitStatus {
  if (percentage >= 100) return 'reached'
  if (percentage >= USAGE_LIMIT_APPROACHING_PERCENTAGE) return 'approaching'
  return 'ok'
}

/**
 * Usage against plan limits, closest to its limit first. A resource without a
 * positive limit (unlimited, unavailable on the plan, or shown without one) has
 * nothing to approach and is left out. Equal shares keep the input order.
 */
export function getUsageLimits(resources: UsageLimitSource[]): UsageLimit[] {
  return resources
    .flatMap((resource): UsageLimit[] => {
      if (resource.requiresUpgrade || resource.showLimit === false) return []
      const limit = resource.limit
      if (limit === null || !Number.isFinite(limit) || limit <= 0) return []

      const usage = Number.isFinite(resource.usage)
        ? Math.max(0, resource.usage)
        : 0
      const percentage = (usage / limit) * 100

      return [
        {
          resourceId: resource.resourceId,
          name: resource.name,
          usage,
          limit,
          percentage,
          formatType: resource.formatType,
          status: getUsageLimitStatus(percentage),
        },
      ]
    })
    .sort((a, b) => b.percentage - a.percentage)
}
