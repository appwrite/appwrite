import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  DATABASE_BRANCH_EXPIRY_OPTIONS,
  DATABASE_BRANCH_PENDING_TIMEOUT_MS,
  DEFAULT_DATABASE_BRANCH_EXPIRY,
  DatabaseBranchExpiry,
  DatabaseBranchStatus,
  databaseBranchExpiresAt,
  databaseBranchExpiryTtl,
  databaseBranchPricing,
  databaseBranchStatus,
  estimateDatabaseBranchCost,
  formatDatabaseBranchHourlyPrice,
  formatDatabaseBranchMonthlyPrice,
  isValidDatabaseBranchName,
  unlistedDatabaseBranches,
} from '@/lib/databases/database-branches'
import { isDedicatedDatabaseProvisioningRestrictedPath } from '@/lib/databases/dedicated-database-provisioning-access'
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
  hourlyPrice: 0.01,
  includedHours: 750,
}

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
    expect(isValidDatabaseBranchName('a'.repeat(36))).toBe(true)
  })

  test('rejects names the API refuses', () => {
    expect(isValidDatabaseBranchName('')).toBe(false)
    expect(isValidDatabaseBranchName('-leading')).toBe(false)
    expect(isValidDatabaseBranchName('has space')).toBe(false)
    expect(isValidDatabaseBranchName('feat/a')).toBe(false)
    expect(isValidDatabaseBranchName('a'.repeat(37))).toBe(false)
  })
})

describe('database branch status', () => {
  test('reads sleeping and running', () => {
    expect(databaseBranchStatus('sleeping')).toBe(DatabaseBranchStatus.Sleeping)
    expect(databaseBranchStatus('running')).toBe(DatabaseBranchStatus.Running)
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
      computeHourlyUsd: 0.01,
      accruesCompute: true,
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

  test('reads the rates from the plan and the specification', () => {
    const plan = {
      databaseBranchHours: 750,
      usage: { databaseBranchHours: { price: 0.01 } },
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
    })
  })

  test('formats hourly and monthly prices', () => {
    expect(formatDatabaseBranchHourlyPrice(0.01)).toBe('$0.01/hour')
    expect(formatDatabaseBranchHourlyPrice(0.005)).toBe('$0.005/hour')
    expect(formatDatabaseBranchMonthlyPrice(5)).toBe('$5.00/mo')
    expect(formatDatabaseBranchMonthlyPrice(1.125)).toBe('$1.13/mo')
  })
})

describe('pending database branches', () => {
  const now = 1_000_000

  test('keeps a created branch until the list shows it', () => {
    const pending = [
      { name: 'feature-a', createdAt: now },
      { name: 'feature-b', createdAt: now },
    ]
    expect(
      unlistedDatabaseBranches(pending, [{ branchName: 'feature-a' }], now),
    ).toEqual([{ name: 'feature-b', createdAt: now }])
  })

  test('stops waiting for a branch that never appears', () => {
    const pending = [
      { name: 'stuck', createdAt: now - DATABASE_BRANCH_PENDING_TIMEOUT_MS },
    ]
    expect(unlistedDatabaseBranches(pending, [], now)).toEqual([])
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
