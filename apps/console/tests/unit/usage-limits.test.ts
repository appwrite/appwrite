/**
 * The projects page's usage column lists plan limits closest to being hit
 * first, and leaves out what has no limit to approach.
 */

import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { buildOrganizationUsageCategoriesFromAggregation } from '@/lib/billing/project-breakdown-resources'
import {
  getUsageLimitStatus,
  getUsageLimits,
  type UsageLimitSource,
} from '@/lib/billing/usage-limits'

function source(overrides: Partial<UsageLimitSource>): UsageLimitSource {
  return {
    resourceId: 'executions',
    name: 'Executions',
    usage: 0,
    limit: 100,
    formatType: 'number',
    ...overrides,
  }
}

describe('getUsageLimitStatus', () => {
  test('is approaching from 80% and reached from 100%', () => {
    expect(getUsageLimitStatus(79.9)).toBe('ok')
    expect(getUsageLimitStatus(80)).toBe('approaching')
    expect(getUsageLimitStatus(99.9)).toBe('approaching')
    expect(getUsageLimitStatus(100)).toBe('reached')
    expect(getUsageLimitStatus(250)).toBe('reached')
  })
})

describe('getUsageLimits', () => {
  test('review credits are approaching once one normal review is left', () => {
    const status = (usage: number, limit: number) =>
      getUsageLimits([source({ resourceId: 'reviewCredits', usage, limit })])[0]
        .status

    expect(status(40, 100)).toBe('ok')
    expect(status(50, 100)).toBe('approaching')
    expect(status(1500, 2000)).toBe('ok')
    expect(status(1600, 2000)).toBe('approaching')
    expect(getUsageLimits([source({ usage: 50, limit: 100 })])[0].status).toBe(
      'ok',
    )
  })

  test('orders resources by share of their limit, highest first', () => {
    const limits = getUsageLimits([
      source({ resourceId: 'bandwidth', usage: 10, limit: 100 }),
      source({ resourceId: 'storage', usage: 95, limit: 100 }),
      source({ resourceId: 'mau', usage: 150, limit: 100 }),
      source({ resourceId: 'executions', usage: 50, limit: 100 }),
    ])

    expect(limits.map((limit) => limit.resourceId)).toEqual([
      'mau',
      'storage',
      'executions',
      'bandwidth',
    ])
    expect(limits.map((limit) => limit.status)).toEqual([
      'reached',
      'approaching',
      'ok',
      'ok',
    ])
    expect(limits[0].percentage).toBe(150)
  })

  test('keeps the input order for equal shares', () => {
    const limits = getUsageLimits([
      source({ resourceId: 'bandwidth' }),
      source({ resourceId: 'storage' }),
      source({ resourceId: 'mau' }),
    ])

    expect(limits.map((limit) => limit.resourceId)).toEqual([
      'bandwidth',
      'storage',
      'mau',
    ])
  })

  test('leaves out resources with no limit to approach', () => {
    const limits = getUsageLimits([
      source({ resourceId: 'unlimited', limit: null }),
      source({ resourceId: 'zero', limit: 0 }),
      source({ resourceId: 'disabled', limit: null, requiresUpgrade: true }),
      source({ resourceId: 'hidden', limit: 100, showLimit: false }),
      source({ resourceId: 'kept', limit: 100, usage: 1 }),
    ])

    expect(limits.map((limit) => limit.resourceId)).toEqual(['kept'])
  })

  test('treats negative or missing usage as none', () => {
    const [limit] = getUsageLimits([source({ usage: Number.NaN })])
    expect(limit.usage).toBe(0)
    expect(limit.percentage).toBe(0)
    expect(limit.status).toBe('ok')
  })

  test('reads Free plan limits from the billing usage builder in the same units as usage', () => {
    const plan = {
      bandwidth: 5,
      storage: 2,
      users: 75_000,
      executions: 750_000,
      databasesReads: 500_000,
      databasesWrites: 250_000,
      imageTransformations: -1,
    } as unknown as Models.BillingPlan
    const categories = buildOrganizationUsageCategoriesFromAggregation(
      [
        { resourceId: 'bandwidth', value: 4_500_000_000 },
        { resourceId: 'storage', value: 200_000_000 },
        { resourceId: 'databasesReads', value: 500_000 },
        { resourceId: 'imageTransformations', value: 10 },
      ],
      plan,
    )

    const limits = getUsageLimits(
      categories.flatMap((category) => category.resources),
    )
    const byId = new Map(limits.map((limit) => [limit.resourceId, limit]))

    expect(limits[0].resourceId).toBe('databasesReads')
    expect(byId.get('databasesReads')?.status).toBe('reached')
    expect(byId.get('bandwidth')?.limit).toBe(5_000_000_000)
    expect(byId.get('bandwidth')?.percentage).toBe(90)
    expect(byId.get('bandwidth')?.status).toBe('approaching')
    expect(byId.get('storage')?.percentage).toBe(10)
    expect(byId.has('imageTransformations')).toBe(false)
  })

  test('counts auth emails without a limit to approach', () => {
    const plan = { users: 75_000 } as unknown as Models.BillingPlan
    const authEmail = (resources: { resourceId: string; value: number }[]) =>
      buildOrganizationUsageCategoriesFromAggregation(resources, plan)
        .flatMap((category) => category.resources)
        .filter((resource) => resource.resourceId === 'authEmail')

    const [row] = authEmail([{ resourceId: 'authEmail', value: 1_200 }])
    expect(row).toMatchObject({
      category: 'auth',
      usage: 1_200,
      limit: null,
      cost: 0,
      showLimit: false,
      requiresUpgrade: false,
    })
    expect(getUsageLimits([row])).toEqual([])
    expect(authEmail([])[0].usage).toBe(0)
  })
})
