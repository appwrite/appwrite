import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  getReachedPlanUsageLimitKeys,
  getSingleRecognizedPlanUsageLimitLabel,
  isPlanUsageLimitReached,
  isProjectLockedByPlanUsage,
  isReviewCreditsLimitReached,
} from '@/lib/billing/billing-limits'
import { getUsagePlanOverages } from '@/lib/billing/usage-plan-overages'
import { buildOrganizationUsageCategoriesFromAggregation } from '@/lib/billing/project-breakdown-resources'
import { allowsReviewCreditsOverage } from '@/lib/appwrite/organization-review-credits'

describe('review credits billing limits', () => {
  const free = 'tier-0'

  test('feature-only limits suspend Free and Education organizations', () => {
    for (const billingPlan of [free, 'auto-1']) {
      for (const billingLimits of [
        { reviewCredits: 120 },
        { analyticsEvents: 101 },
      ]) {
        const organization = { billingLimits, billingPlan }

        expect(isPlanUsageLimitReached(organization)).toBe(true)
        expect(isProjectLockedByPlanUsage(organization)).toBe(true)
      }
    }
    expect(isReviewCreditsLimitReached({ reviewCredits: 120 })).toBe(true)
    expect(
      getSingleRecognizedPlanUsageLimitLabel({ reviewCredits: 120 }, free),
    ).toBe('Code review credits')
  })

  test('feature-only limits never suspend other plans', () => {
    for (const billingPlan of ['prepaid-tier-1', 'tier-1', 'tier-2']) {
      for (const billingLimits of [
        { reviewCredits: 120 },
        { analyticsEvents: 101 },
        { databasesReads: 101, embeddingsMinilmTokens: 101 },
      ]) {
        const organization = { billingLimits, billingPlan }

        expect(
          getReachedPlanUsageLimitKeys(billingLimits, billingPlan),
        ).toEqual([])
        expect(isPlanUsageLimitReached(organization)).toBe(false)
        expect(isProjectLockedByPlanUsage(organization)).toBe(false)
      }
    }
  })

  test('other limits suspend every plan', () => {
    const organization = {
      billingLimits: { analyticsEvents: 101, GBHours: 101 },
      billingPlan: 'prepaid-tier-1',
    }

    expect(isPlanUsageLimitReached(organization)).toBe(true)
    expect(isProjectLockedByPlanUsage(organization)).toBe(true)
    expect(
      getSingleRecognizedPlanUsageLimitLabel(
        organization.billingLimits,
        organization.billingPlan,
      ),
    ).toBe('GB-hours')
  })

  test('feature-metered limits are named in the message', () => {
    expect(
      getSingleRecognizedPlanUsageLimitLabel({ analyticsEvents: 101 }, free),
    ).toBe('Analytics events')
    expect(
      getSingleRecognizedPlanUsageLimitLabel(
        { embeddingsNomicTokens: 101 },
        free,
      ),
    ).toBe('Text embeddings (Nomic)')
    expect(
      getSingleRecognizedPlanUsageLimitLabel(
        { embeddingsMinilmTokens: 101 },
        free,
      ),
    ).toBe('Text embeddings (MiniLM)')
  })

  test('several limits fall back to the generic message', () => {
    const billingLimits = { reviewCredits: 120, GBHours: 101 }

    expect(getReachedPlanUsageLimitKeys(billingLimits, free)).toEqual([
      'reviewCredits',
      'GBHours',
    ])
    expect(
      getSingleRecognizedPlanUsageLimitLabel(billingLimits, free),
    ).toBeNull()
  })

  test('the budget cap is not a plan usage limit', () => {
    expect(getReachedPlanUsageLimitKeys({ budgetLimit: 120 })).toEqual([])
  })

  test('credits under the allowance are not a limit', () => {
    expect(isReviewCreditsLimitReached({ reviewCredits: 99 })).toBe(false)
    expect(isReviewCreditsLimitReached(null)).toBe(false)
  })
})

describe('review credits usage', () => {
  const plan = { reviewCredits: 20 } as unknown as Models.BillingPlan

  test('credits past the allowance are an overage row', () => {
    const usage = {
      reviewCreditsTotal: 40,
    } as unknown as Models.UsageOrganization

    expect(getUsagePlanOverages(usage, plan)).toEqual([
      {
        id: 'reviewCredits',
        name: 'Code review credits',
        usage: 40,
        limit: 20,
        format: 'number',
      },
    ])
  })

  test('per-project plans compare the busiest project, not the total', () => {
    const perProjectPlan = {
      reviewCredits: 20,
      usagePerProject: true,
    } as unknown as Models.BillingPlan
    const within = {
      reviewCreditsTotal: 40,
      projects: [{ reviewCredits: 20 }, { reviewCredits: 20 }],
    } as unknown as Models.UsageOrganization
    const over = {
      reviewCreditsTotal: 40,
      projects: [{ reviewCredits: 30 }, { reviewCredits: 10 }],
    } as unknown as Models.UsageOrganization

    expect(getUsagePlanOverages(within, perProjectPlan)).toEqual([])
    expect(getUsagePlanOverages(over, perProjectPlan)).toEqual([
      expect.objectContaining({ id: 'reviewCredits', usage: 30, limit: 20 }),
    ])
  })

  test('older responses without the total count as zero', () => {
    const usage = {} as unknown as Models.UsageOrganization

    expect(getUsagePlanOverages(usage, plan)).toEqual([])
  })

  test('organization usage lists review credits under Reviews', () => {
    const categories = buildOrganizationUsageCategoriesFromAggregation(
      [{ resourceId: 'reviewCredits', value: 30, amount: 0.05 }],
      plan,
    )
    const reviews = categories.find((category) => category.id === 'reviews')

    expect(reviews?.resources).toEqual([
      expect.objectContaining({
        resourceId: 'reviewCredits',
        usage: 30,
        limit: 20,
        cost: 0.05,
      }),
    ])
  })
})

describe('extra review credits switch', () => {
  test('organizations that never chose keep buying extra credits', () => {
    expect(allowsReviewCreditsOverage({})).toBe(true)
    expect(allowsReviewCreditsOverage(null)).toBe(true)
    expect(allowsReviewCreditsOverage({ reviewCreditsOverage: true })).toBe(
      true,
    )
  })

  test('turned off stops at the included credits', () => {
    expect(allowsReviewCreditsOverage({ reviewCreditsOverage: false })).toBe(
      false,
    )
  })
})
