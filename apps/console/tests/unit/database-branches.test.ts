import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  DATABASE_BRANCH_EXPIRY_OPTIONS,
  DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS,
  DATABASE_BRANCH_PENDING_TIMEOUT_MS,
  DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS,
  DEFAULT_DATABASE_BRANCH_EXPIRY,
  DatabaseBranchExpiry,
  DatabaseBranchStatus,
  DatabaseBranchesView,
  databaseBranchExpiresAt,
  databaseBranchExpiryTtl,
  databaseBranchPricing,
  databaseBranchStatus,
  databaseBranchesRefetchInterval,
  databaseBranchesView,
  describeDatabaseBranchPricing,
  describeExpiredDatabaseBranches,
  estimateDatabaseBranchCost,
  formatDatabaseBranchHourlyPrice,
  formatDatabaseBranchMonthlyPrice,
  hasCreatingDatabaseBranches,
  isDatabaseBranchConnectable,
  isValidDatabaseBranchName,
  pendingDatabaseBranch,
  pendingDatabaseBranchesDeadline,
  settlePendingDatabaseBranches,
  unlistedDatabaseBranches,
} from '@/lib/databases/database-branches'
import { BillingUsageScope } from '@/lib/billing/database-branch-hours'
import { isDedicatedDatabaseProvisioningRestrictedPath } from '@/lib/databases/dedicated-database-provisioning-access'
import { databaseBranchesQueryOptions } from '@/lib/react-query/hooks/dedicated-database-branches'
import {
  isMysqlDatabaseTabSegment,
  mysqlDatabaseTabLink,
  parseMysqlDatabaseTabFromPathname,
} from '@/lib/mysql-database-routes'
import {
  isPostgresDatabaseTabSegment,
  parsePostgresDatabaseTabFromPathname,
  postgresDatabaseTabLink,
} from '@/lib/postgres-database-routes'

const MIN_TTL_SECONDS = 300
const MAX_TTL_SECONDS = 604_800

const PRICING = {
  storageOverageRate: 0.25,
  hourlyPrice: 0.02,
  includedHours: 500,
  allowanceScope: BillingUsageScope.Organization,
}

type BranchesRefetchInterval = (query: {
  state: { data?: { branches: { status: string }[] } }
}) => number

describe('database branch expiry', () => {
  test('offers 1 hour, 24 hours, 7 days and never', () => {
    expect(DATABASE_BRANCH_EXPIRY_OPTIONS.map((option) => option.ttl)).toEqual([
      3_600,
      86_400,
      604_800,
      null,
    ])
  })

  test('keeps every finite ttl inside the API range', () => {
    for (const option of DATABASE_BRANCH_EXPIRY_OPTIONS) {
      if (option.ttl === null) continue
      expect(option.ttl).toBeGreaterThanOrEqual(MIN_TTL_SECONDS)
      expect(option.ttl).toBeLessThanOrEqual(MAX_TTL_SECONDS)
    }
  })

  test('sends no ttl for a branch that never expires', () => {
    expect(databaseBranchExpiryTtl(DatabaseBranchExpiry.Never)).toBeNull()
    expect(databaseBranchExpiryTtl(DatabaseBranchExpiry.Day)).toBe(86_400)
  })

  test('defaults to no expiry, like the API', () => {
    expect(DEFAULT_DATABASE_BRANCH_EXPIRY).toBe(DatabaseBranchExpiry.Never)
  })

  test('reads a unix expiry and treats null as never', () => {
    expect(databaseBranchExpiresAt(1_767_225_600)?.toISOString()).toBe(
      '2026-01-01T00:00:00.000Z',
    )
    expect(databaseBranchExpiresAt(null)).toBeNull()
    expect(databaseBranchExpiresAt(undefined)).toBeNull()
    expect(databaseBranchExpiresAt(0)).toBeNull()
  })
})

describe('database branch names', () => {
  test('accepts custom id characters', () => {
    expect(isValidDatabaseBranchName('feature-checkout')).toBe(true)
    expect(isValidDatabaseBranchName('v2.1_migration')).toBe(true)
    expect(isValidDatabaseBranchName('Feature-Checkout')).toBe(true)
    expect(isValidDatabaseBranchName('a'.repeat(36))).toBe(true)
  })

  test('accepts a single letter or digit', () => {
    expect(isValidDatabaseBranchName('a')).toBe(true)
    expect(isValidDatabaseBranchName('7')).toBe(true)
  })

  test('rejects names the API refuses', () => {
    expect(isValidDatabaseBranchName('')).toBe(false)
    expect(isValidDatabaseBranchName('-leading')).toBe(false)
    expect(isValidDatabaseBranchName('has space')).toBe(false)
    expect(isValidDatabaseBranchName('feat/a')).toBe(false)
    expect(isValidDatabaseBranchName('caf\u00e9')).toBe(false)
    expect(isValidDatabaseBranchName('a'.repeat(37))).toBe(false)
  })

  test.each(['trailing.', 'trailing_', 'trailing-', '.', '_', '-'])(
    'rejects %p, which does not end with a letter or digit',
    (name) => {
      expect(isValidDatabaseBranchName(name)).toBe(false)
    },
  )
})

describe('database branch status', () => {
  test('reads creating, sleeping and running', () => {
    expect(databaseBranchStatus('creating')).toBe(DatabaseBranchStatus.Creating)
    expect(databaseBranchStatus('sleeping')).toBe(DatabaseBranchStatus.Sleeping)
    expect(databaseBranchStatus('running')).toBe(DatabaseBranchStatus.Running)
  })

  test('a creating branch is not connectable yet', () => {
    expect(isDatabaseBranchConnectable(DatabaseBranchStatus.Creating)).toBe(
      false,
    )
    expect(isDatabaseBranchConnectable(DatabaseBranchStatus.Running)).toBe(true)
    expect(isDatabaseBranchConnectable(DatabaseBranchStatus.Sleeping)).toBe(
      true,
    )
  })

  test('finds branches the API still reports as creating', () => {
    expect(
      hasCreatingDatabaseBranches([
        { status: 'running' },
        { status: 'creating' },
      ]),
    ).toBe(true)
    expect(
      hasCreatingDatabaseBranches([
        { status: 'running' },
        { status: 'sleeping' },
      ]),
    ).toBe(false)
    expect(hasCreatingDatabaseBranches([])).toBe(false)
  })

  test('treats a branch without a status as running', () => {
    expect(databaseBranchStatus(undefined)).toBe(DatabaseBranchStatus.Running)
    expect(databaseBranchStatus(null)).toBe(DatabaseBranchStatus.Running)
  })
})

describe('database branch cost', () => {
  test('bills storage per GB-month and compute per running hour', () => {
    expect(
      estimateDatabaseBranchCost(DatabaseBranchStatus.Running, 20, PRICING),
    ).toEqual({
      storageMonthlyUsd: 5,
      computeHourlyUsd: 0.02,
      accruesCompute: true,
    })
  })

  test('accrues no compute while creating', () => {
    expect(
      estimateDatabaseBranchCost(DatabaseBranchStatus.Creating, 20, PRICING),
    ).toEqual({
      storageMonthlyUsd: 5,
      computeHourlyUsd: 0,
      accruesCompute: false,
    })
  })

  test('accrues no compute while sleeping', () => {
    expect(
      estimateDatabaseBranchCost(DatabaseBranchStatus.Sleeping, 20, PRICING),
    ).toEqual({
      storageMonthlyUsd: 5,
      computeHourlyUsd: 0,
      accruesCompute: false,
    })
  })

  test('reads a per-project allowance from a plan that bills usage per project', () => {
    const plan = {
      databaseBranchHours: 500,
      usagePerProject: true,
      usage: { databaseBranchHours: { price: 0.02 } },
    } as unknown as Models.BillingPlan
    expect(databaseBranchPricing(plan, undefined).allowanceScope).toBe(
      BillingUsageScope.Project,
    )
  })

  test('describes an allowance included per project', () => {
    expect(
      describeDatabaseBranchPricing({
        ...PRICING,
        allowanceScope: BillingUsageScope.Project,
      }),
    ).toBe(
      'Branch compute is $0.02 per hour, with 500 hours included per project each month. Storage is billed per GB-month at the overage rate.',
    )
  })

  test('describes an allowance shared across the organization', () => {
    expect(
      describeDatabaseBranchPricing({ ...PRICING, includedHours: 1000 }),
    ).toBe(
      'Branch compute is $0.02 per hour, with 1,000 hours included across the organization each month. Storage is billed per GB-month at the overage rate.',
    )
  })

  test('reads the rates from the plan and the specification', () => {
    const plan = {
      databaseBranchHours: 500,
      usage: { databaseBranchHours: { price: 0.02 } },
    } as unknown as Models.BillingPlan
    const specification = {
      storageOverageRate: 0.25,
    } as Models.DedicatedDatabaseSpecification
    expect(databaseBranchPricing(plan, specification)).toEqual(PRICING)
  })

  test('prices nothing before the plan and specification load', () => {
    expect(databaseBranchPricing(null, undefined)).toEqual({
      storageOverageRate: 0,
      hourlyPrice: 0,
      includedHours: 0,
      allowanceScope: BillingUsageScope.Organization,
    })
  })

  test('formats hourly and monthly prices without a unit suffix', () => {
    expect(formatDatabaseBranchHourlyPrice(0.02)).toBe('$0.02')
    expect(formatDatabaseBranchHourlyPrice(0.005)).toBe('$0.005')
    expect(formatDatabaseBranchMonthlyPrice(5)).toBe('$5.00')
    expect(formatDatabaseBranchMonthlyPrice(1.125)).toBe('$1.13')
  })
})

describe('pending database branches', () => {
  const now = 1_000_000

  function pending(name: string, createdAt = now) {
    return { name, createdAt, expiresAt: null }
  }

  test('records the expiry a new branch was created with', () => {
    expect(pendingDatabaseBranch('feature-a', null, now)).toEqual({
      name: 'feature-a',
      createdAt: now,
      expiresAt: null,
    })
    expect(pendingDatabaseBranch('feature-a', 3_600, now)).toEqual({
      name: 'feature-a',
      createdAt: now,
      expiresAt: 1_000 + 3_600,
    })
  })

  test('keeps a created branch until the list shows it', () => {
    expect(
      unlistedDatabaseBranches(
        [pending('feature-a'), pending('feature-b')],
        [{ branchId: 'feature-a', branchName: 'feature-a' }],
      ),
    ).toEqual([pending('feature-b')])
  })

  test('hands over to a listed branch matched by name or by id', () => {
    expect(
      unlistedDatabaseBranches(
        [pending('by-name'), pending('by-id')],
        [
          { branchId: '00000007', branchName: 'by-name' },
          { branchId: 'by-id', branchName: 'renamed' },
        ],
      ),
    ).toEqual([])
  })

  test('hands over to a server row that is still creating in the same list', () => {
    const listed = [{ branchId: 'feature-a', branchName: 'feature-a' }]
    const settled = settlePendingDatabaseBranches(
      [pending('feature-a')],
      listed,
      now,
    )

    expect(settled).toEqual({ waiting: [], expired: [] })
    expect(unlistedDatabaseBranches([pending('feature-a')], listed)).toEqual([])
  })

  test('a list fetched before the branch was added still hands over once it lists it', () => {
    const waiting = settlePendingDatabaseBranches(
      [pending('feature-a')],
      [],
      now,
    ).waiting

    expect(waiting).toEqual([pending('feature-a')])
    expect(
      settlePendingDatabaseBranches(
        waiting,
        [{ branchId: 'feature-a', branchName: 'feature-a' }],
        now + DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS,
      ),
    ).toEqual({ waiting: [], expired: [] })
  })

  test('stops waiting for a branch that never appears', () => {
    const stuck = pending('stuck', now - DATABASE_BRANCH_PENDING_TIMEOUT_MS)

    expect(settlePendingDatabaseBranches([stuck], [], now)).toEqual({
      waiting: [],
      expired: [stuck],
    })
  })

  test('a branch listed at the deadline is handed over, not expired', () => {
    const late = pending('late', now - DATABASE_BRANCH_PENDING_TIMEOUT_MS)

    expect(
      settlePendingDatabaseBranches(
        [late],
        [{ branchId: 'late', branchName: 'late' }],
        now,
      ),
    ).toEqual({ waiting: [], expired: [] })
  })

  test('tells the user which branches never appeared', () => {
    expect(
      describeExpiredDatabaseBranches([
        pending('feature-a'),
        pending('feature-b'),
      ]),
    ).toBe(
      'feature-a, feature-b did not appear in the list within 10 minutes. Creation may still finish, or it may have failed. Check again later, or create the branch again.',
    )
  })

  test('a given up branch that appears later is no longer overdue', () => {
    const overdue = settlePendingDatabaseBranches(
      [pending('slow', now - DATABASE_BRANCH_PENDING_TIMEOUT_MS)],
      [],
      now,
    ).expired

    expect(overdue).toHaveLength(1)
    expect(
      unlistedDatabaseBranches(overdue, [
        { branchId: 'slow', branchName: 'slow' },
      ]),
    ).toEqual([])
  })

  test('waits until the oldest pending branch gives up', () => {
    expect(pendingDatabaseBranchesDeadline([])).toBeNull()
    expect(
      pendingDatabaseBranchesDeadline([
        pending('newer', now + 5_000),
        pending('older', now),
      ]),
    ).toBe(now + DATABASE_BRANCH_PENDING_TIMEOUT_MS)
  })
})

describe('database branches view', () => {
  test('shows the table while loading or when there are rows', () => {
    expect(
      databaseBranchesView({ isLoading: true, isError: false, rows: 0 }),
    ).toBe(DatabaseBranchesView.List)
    expect(
      databaseBranchesView({ isLoading: false, isError: false, rows: 2 }),
    ).toBe(DatabaseBranchesView.List)
  })

  test('keeps listed branches visible when a refresh fails', () => {
    expect(
      databaseBranchesView({ isLoading: false, isError: true, rows: 1 }),
    ).toBe(DatabaseBranchesView.List)
  })

  test('shows an error, not the empty state, when the list fails to load', () => {
    expect(
      databaseBranchesView({ isLoading: false, isError: true, rows: 0 }),
    ).toBe(DatabaseBranchesView.Error)
  })

  test('shows the empty state only for a loaded empty list', () => {
    expect(
      databaseBranchesView({ isLoading: false, isError: false, rows: 0 }),
    ).toBe(DatabaseBranchesView.Empty)
  })
})

describe('database branches refresh', () => {
  test('polls fast while a branch is being created', () => {
    expect(databaseBranchesRefetchInterval(true)).toBe(
      DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS,
    )
  })

  test('keeps running and sleeping status current otherwise', () => {
    expect(databaseBranchesRefetchInterval(false)).toBe(
      DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS,
    )
  })

  test('refetches a stale list on mount and on focus', () => {
    const options = databaseBranchesQueryOptions('p1', 'd1', 'postgresql')

    expect(options.refetchOnMount).toBe(true)
    expect(options.refetchOnWindowFocus).toBe(true)
    expect(options.staleTime).toBe(DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS)
    const refetchInterval =
      options.refetchInterval as unknown as BranchesRefetchInterval
    expect(
      refetchInterval({
        state: { data: { branches: [{ status: 'running' }] } },
      }),
    ).toBe(DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS)
  })

  test('polls fast while a listed branch is still creating', () => {
    const refetchInterval = databaseBranchesQueryOptions(
      'p1',
      'd1',
      'postgresql',
    ).refetchInterval as unknown as BranchesRefetchInterval

    expect(
      refetchInterval({
        state: {
          data: { branches: [{ status: 'running' }, { status: 'creating' }] },
        },
      }),
    ).toBe(DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS)
  })

  test('polls fast while a created branch is not listed yet', () => {
    const refetchInterval = databaseBranchesQueryOptions(
      'p1',
      'd1',
      'postgresql',
      true,
    ).refetchInterval as unknown as BranchesRefetchInterval

    expect(refetchInterval({ state: {} })).toBe(
      DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS,
    )
  })
})

describe('branches tab routes', () => {
  test('postgres and mysql both have a branches tab', () => {
    expect(isPostgresDatabaseTabSegment('branches')).toBe(true)
    expect(isMysqlDatabaseTabSegment('branches')).toBe(true)
    expect(postgresDatabaseTabLink('p1', 'd1', 'branches').to).toBe(
      '/projects/$projectId/databases/postgres/$databaseId/branches',
    )
    expect(mysqlDatabaseTabLink('p1', 'd1', 'branches').to).toBe(
      '/projects/$projectId/databases/mysql/$databaseId/branches',
    )
  })

  test('reads the branches tab from the path', () => {
    expect(
      parsePostgresDatabaseTabFromPathname(
        '/projects/p1/databases/postgres/d1/branches',
      ),
    ).toBe('branches')
    expect(
      parseMysqlDatabaseTabFromPathname(
        '/projects/p1/databases/mysql/d1/branches',
      ),
    ).toBe('branches')
  })

  test('is unavailable while the database is provisioning', () => {
    expect(
      isDedicatedDatabaseProvisioningRestrictedPath(
        '/projects/p1/databases/postgres/d1/branches',
      ),
    ).toBe(true)
  })
})
