import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  DATABASE_BRANCH_HOURS_RESOURCE_ID,
  describeDatabaseBranchHours,
  formatDatabaseBranchHours,
  getDatabaseBranchHoursBilling,
  getDatabaseBranchHoursPlan,
  getDatabaseBranchHoursUsage,
} from '@/lib/billing/database-branch-hours'
import {
  BILLING_PROJECT_RESOURCE_ID_ORDER,
  buildOrganizationUsageCategoriesFromAggregation,
  getBillingPlanResourceLimit,
  groupDedicatedDbBillingResources,
  resolveBillingProjectResourceMapping,
  type BillingProjectResourceItem,
} from '@/lib/billing/project-breakdown-resources'
import { getBillingLimitResourceLabel } from '@/lib/billing/billing-limits'

function plan(included: number, price = 0.01): Models.BillingPlan {
  return {
    databaseBranchHours: included,
    usage: {
      databaseBranchHours: {
        name: 'Database branch hours',
        unit: 'hour',
        currency: 'USD',
        price,
        value: 1,
        invoiceDesc:
          'Hours database branches ran, beyond the hours your plan includes.',
      },
    },
  } as unknown as Models.BillingPlan
}

const free = plan(0)
const pro = plan(750)
const scale = plan(2250)

describe('getDatabaseBranchHoursPlan', () => {
  test('reads the included hours and hourly price from the plan', () => {
    expect(getDatabaseBranchHoursPlan(scale)).toEqual({
      included: 2250,
      hourlyPrice: 0.01,
      currency: 'USD',
    })
  })

  test('a missing plan includes nothing at no price', () => {
    expect(getDatabaseBranchHoursPlan(undefined)).toEqual({
      included: 0,
      hourlyPrice: 0,
      currency: 'USD',
    })
  })

  test('a negative or non-finite plan value counts as zero', () => {
    expect(getDatabaseBranchHoursPlan(plan(-1, Number.NaN))).toEqual({
      included: 0,
      hourlyPrice: 0,
      currency: 'USD',
    })
  })
})

describe('database branch hours billing', () => {
  test('hours within the allowance cost nothing', () => {
    expect(getDatabaseBranchHoursBilling(512.25, pro)).toEqual({
      used: 512.25,
      included: 750,
      overageHours: 0,
      hourlyPrice: 0.01,
      overageCost: 0,
      currency: 'USD',
    })
  })

  test('hours beyond the allowance round up to whole hours', () => {
    const billing = getDatabaseBranchHoursBilling(760.2, pro)

    expect(billing.overageHours).toBe(11)
    expect(billing.overageCost).toBeCloseTo(0.11, 10)
  })

  test('scale includes 2250 hours', () => {
    expect(getDatabaseBranchHoursBilling(2250, scale).overageHours).toBe(0)
    expect(getDatabaseBranchHoursBilling(2250.5, scale).overageHours).toBe(1)
  })

  test('free includes no hours', () => {
    const billing = getDatabaseBranchHoursBilling(3.4, free)

    expect(billing.included).toBe(0)
    expect(billing.overageHours).toBe(4)
    expect(billing.overageCost).toBeCloseTo(0.04, 10)
  })

  test('a plan without branch hour pricing bills nothing', () => {
    expect(getDatabaseBranchHoursBilling(40, null)).toEqual({
      used: 40,
      included: 0,
      overageHours: 40,
      hourlyPrice: 0,
      overageCost: 0,
      currency: 'USD',
    })
  })

  test('invalid usage counts as zero hours', () => {
    expect(getDatabaseBranchHoursBilling(Number.NaN, pro).used).toBe(0)
    expect(getDatabaseBranchHoursBilling(-5, pro).used).toBe(0)
  })
})

describe('formatDatabaseBranchHours', () => {
  test.each([
    [0, '0'],
    [0.05, '0.05'],
    [1.5, '1.5'],
    [2, '2'],
    [12.34, '12.3'],
    [20, '20'],
    [512.6, '513'],
    [2250, '2.3K'],
  ])('%p hours read as %p', (hours, expected) => {
    expect(formatDatabaseBranchHours(hours)).toBe(expected)
  })
})

describe('describeDatabaseBranchHours', () => {
  test('names the allowance and the hourly price', () => {
    expect(
      describeDatabaseBranchHours(getDatabaseBranchHoursBilling(100, pro)),
    ).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours, then $0.01 per hour.',
    )
  })

  test('adds the estimated overage cost past the allowance', () => {
    expect(
      describeDatabaseBranchHours(getDatabaseBranchHoursBilling(850, pro)),
    ).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours, then $0.01 per hour. 100 hours beyond the allowance, estimated at $1.00.',
    )
  })

  test('omits the allowance when the plan includes none', () => {
    expect(
      describeDatabaseBranchHours(getDatabaseBranchHoursBilling(0, free)),
    ).toBe(
      'Hours database branches ran this billing period, at $0.01 per hour.',
    )
  })

  test('usage label and description for a billing row', () => {
    expect(getDatabaseBranchHoursUsage(12.34, pro)).toEqual({
      usageLabel: '12.3',
      usageDescription:
        'Hours database branches ran this billing period. Your plan includes 750 hours, then $0.01 per hour.',
    })
  })
})

describe('database branch hours in org billing', () => {
  test('maps to a dedicated databases row limited by the plan allowance', () => {
    expect(
      resolveBillingProjectResourceMapping(
        DATABASE_BRANCH_HOURS_RESOURCE_ID,
        pro,
      ),
    ).toEqual({
      name: 'Database branch hours',
      format: 'number',
      planKey: 'databaseBranchHours',
      category: 'dedicated-databases',
      showOnlyWhenUsed: true,
    })
    expect(getBillingPlanResourceLimit(pro, 'databaseBranchHours')).toBe(750)
    expect(getBillingPlanResourceLimit(scale, 'databaseBranchHours')).toBe(2250)
    expect(getBillingPlanResourceLimit(free, 'databaseBranchHours')).toBe(0)
  })

  test('sorts after the dedicated database metrics and before compute', () => {
    const index = BILLING_PROJECT_RESOURCE_ID_ORDER.indexOf(
      DATABASE_BRANCH_HOURS_RESOURCE_ID,
    )

    expect(index).toBeGreaterThan(
      BILLING_PROJECT_RESOURCE_ID_ORDER.indexOf('dedicatedDbExtensions'),
    )
    expect(index).toBeLessThan(
      BILLING_PROJECT_RESOURCE_ID_ORDER.indexOf('executions'),
    )
  })

  test('renders outside the per-specification groups', () => {
    const row: BillingProjectResourceItem = {
      resourceId: DATABASE_BRANCH_HOURS_RESOURCE_ID,
      name: 'Database branch hours',
      usage: 12,
      limit: 750,
      cost: 0,
      formatType: 'number',
      category: 'dedicated-databases',
    }

    expect(groupDedicatedDbBillingResources([row], pro)).toEqual({
      specGroups: [],
      ungrouped: [row],
    })
  })

  test('stays off the free plan usage limits when unused', () => {
    const resources = buildOrganizationUsageCategoriesFromAggregation(
      [{ resourceId: DATABASE_BRANCH_HOURS_RESOURCE_ID, value: 0, amount: 0 }],
      free,
    ).flatMap((category) => category.resources)

    expect(
      resources.some(
        (resource) => resource.resourceId === DATABASE_BRANCH_HOURS_RESOURCE_ID,
      ),
    ).toBe(false)
  })

  test('labels a reached branch hours billing limit', () => {
    expect(getBillingLimitResourceLabel('databaseBranchHours')).toBe(
      'Database branch hours',
    )
  })
})
