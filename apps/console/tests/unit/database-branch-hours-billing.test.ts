import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  BillingUsageScope,
  DATABASE_BRANCH_HOURS_RESOURCE_ID,
  databaseBranchHoursAllowanceApplies,
  databaseBranchHoursAllowanceScope,
  databaseBranchHoursFromSeconds,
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
      describeDatabaseBranchHours(
        getDatabaseBranchHoursBilling(100, pro),
        BillingUsageScope.Organization,
      ),
    ).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours across the organization, then $0.01 per hour.',
    )
  })

  test('names an allowance included per project', () => {
    expect(
      describeDatabaseBranchHours(
        getDatabaseBranchHoursBilling(100, pro),
        BillingUsageScope.Project,
      ),
    ).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours per project, then $0.01 per hour.',
    )
  })

  test('adds the estimated overage cost past the allowance', () => {
    expect(
      describeDatabaseBranchHours(
        getDatabaseBranchHoursBilling(850, pro),
        BillingUsageScope.Organization,
      ),
    ).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours across the organization, then $0.01 per hour. 100 hours beyond the allowance, estimated at $1.00.',
    )
  })

  test('omits the allowance when the plan includes none', () => {
    expect(
      describeDatabaseBranchHours(
        getDatabaseBranchHoursBilling(0, free),
        BillingUsageScope.Organization,
      ),
    ).toBe(
      'Hours database branches ran this billing period, at $0.01 per hour.',
    )
  })

  test('usage label and description for an organization billing row', () => {
    expect(
      getDatabaseBranchHoursUsage(
        12.34 * 3_600,
        pro,
        BillingUsageScope.Organization,
      ),
    ).toEqual({
      usage: 12.34,
      usageLabel: '12.3',
      usageDescription:
        'Hours database branches ran this billing period. Your plan includes 750 hours across the organization, then $0.01 per hour.',
    })
  })

  test('a project row shows usage only, never the organization allowance', () => {
    expect(
      getDatabaseBranchHoursUsage(900 * 3_600, pro, BillingUsageScope.Project),
    ).toEqual({
      usage: 900,
      usageLabel: '900',
      usageDescription:
        'Hours database branches in this project ran this billing period. The plan allowance applies to the whole organization.',
      limit: null,
      showLimit: false,
    })
  })

  test('a project row on a per-project plan compares with the allowance', () => {
    const perProject = {
      ...pro,
      usagePerProject: true,
    } as Models.BillingPlan

    expect(
      getDatabaseBranchHoursUsage(
        850 * 3_600,
        perProject,
        BillingUsageScope.Project,
      ),
    ).toEqual({
      usage: 850,
      usageLabel: '850',
      usageDescription:
        'Hours database branches ran this billing period. Your plan includes 750 hours per project, then $0.01 per hour. 100 hours beyond the allowance, estimated at $1.00.',
    })
  })
})

describe('usage recorded in seconds', () => {
  test('converts seconds to hours', () => {
    expect(databaseBranchHoursFromSeconds(3_600)).toBe(1)
    expect(databaseBranchHoursFromSeconds(5_400)).toBe(1.5)
    expect(databaseBranchHoursFromSeconds(null)).toBe(0)
    expect(databaseBranchHoursFromSeconds(-60)).toBe(0)
    expect(databaseBranchHoursFromSeconds(Number.NaN)).toBe(0)
  })

  test('one branch running a whole day is 24 hours, within the Pro allowance', () => {
    const usage = getDatabaseBranchHoursUsage(
      86_400,
      pro,
      BillingUsageScope.Organization,
    )

    expect(usage.usage).toBe(24)
    expect(usage.usageLabel).toBe('24')
    expect(usage.usageDescription).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours across the organization, then $0.01 per hour.',
    )
    expect(
      getDatabaseBranchHoursBilling(databaseBranchHoursFromSeconds(86_400), pro)
        .overageHours,
    ).toBe(0)
  })

  test('one second past the Pro allowance bills one started hour', () => {
    const hours = databaseBranchHoursFromSeconds(2_700_001)
    const billing = getDatabaseBranchHoursBilling(hours, pro)

    expect(hours).toBeCloseTo(750.0003, 4)
    expect(billing.overageHours).toBe(1)
    expect(billing.overageCost).toBe(billing.hourlyPrice)
    expect(
      getDatabaseBranchHoursUsage(
        2_700_001,
        pro,
        BillingUsageScope.Organization,
      ).usageDescription,
    ).toBe(
      'Hours database branches ran this billing period. Your plan includes 750 hours across the organization, then $0.01 per hour. 1 hours beyond the allowance, estimated at $0.01.',
    )
  })

  test.each([
    [1_800, '0.5'],
    [86_400, '24'],
    [2_700_001, '750'],
    [8_100_000, '2.3K'],
  ])('%p seconds read as %p hours', (seconds, expected) => {
    expect(
      getDatabaseBranchHoursUsage(seconds, pro, BillingUsageScope.Organization)
        .usageLabel,
    ).toBe(expected)
  })
})

describe('databaseBranchHoursAllowanceScope', () => {
  test('a plan that bills usage per project includes hours per project', () => {
    expect(
      databaseBranchHoursAllowanceScope({
        ...pro,
        usagePerProject: true,
      } as Models.BillingPlan),
    ).toBe(BillingUsageScope.Project)
  })

  test('an organization-level plan shares hours across the organization', () => {
    expect(databaseBranchHoursAllowanceScope(pro)).toBe(
      BillingUsageScope.Organization,
    )
    expect(databaseBranchHoursAllowanceScope(null)).toBe(
      BillingUsageScope.Organization,
    )
  })
})

describe('databaseBranchHoursAllowanceApplies', () => {
  test('applies to the organization total', () => {
    expect(
      databaseBranchHoursAllowanceApplies(pro, BillingUsageScope.Organization),
    ).toBe(true)
  })

  test('does not apply to one project of a pooled plan', () => {
    expect(
      databaseBranchHoursAllowanceApplies(pro, BillingUsageScope.Project),
    ).toBe(false)
    expect(
      databaseBranchHoursAllowanceApplies(null, BillingUsageScope.Project),
    ).toBe(false)
  })

  test('does not apply to the organization total of a per-project plan', () => {
    expect(
      databaseBranchHoursAllowanceApplies(
        { ...pro, usagePerProject: true } as Models.BillingPlan,
        BillingUsageScope.Organization,
      ),
    ).toBe(false)
  })

  test('applies to each project of a per-project plan', () => {
    expect(
      databaseBranchHoursAllowanceApplies(
        { ...pro, usagePerProject: true } as Models.BillingPlan,
        BillingUsageScope.Project,
      ),
    ).toBe(true)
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

  test('sorts after every other resource, so it lists last among the dedicated database rows', () => {
    expect(BILLING_PROJECT_RESOURCE_ID_ORDER.at(-1)).toBe(
      DATABASE_BRANCH_HOURS_RESOURCE_ID,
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
