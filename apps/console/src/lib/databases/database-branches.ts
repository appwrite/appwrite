import type { Models } from '@appwrite.io/console'
import {
  BillingUsageScope,
  databaseBranchHoursAllowanceScope,
  getDatabaseBranchHoursPlan,
} from '@/lib/billing/database-branch-hours'
import { translate, type Translator } from '@/lib/i18n/translate'

export const DATABASE_BRANCH_NAME_MAX_LENGTH = 36

const DATABASE_BRANCH_NAME_PATTERN = /^[a-zA-Z0-9][a-zA-Z0-9._-]*$/

const SECONDS_PER_HOUR = 3_600

export const DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS = 5_000

export const DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS = 30_000

export const DATABASE_BRANCH_PENDING_TIMEOUT_MS = 10 * 60 * 1_000

export const DatabaseBranchExpiry = {
  Hour: '1h',
  Day: '24h',
  Week: '7d',
  Never: 'never',
} as const

export type DatabaseBranchExpiry =
  (typeof DatabaseBranchExpiry)[keyof typeof DatabaseBranchExpiry]

export type DatabaseBranchExpiryOption = {
  value: DatabaseBranchExpiry
  label: string
  ttl: number | null
}

export const DATABASE_BRANCH_EXPIRY_OPTIONS: readonly DatabaseBranchExpiryOption[] =
  [
    {
      value: DatabaseBranchExpiry.Hour,
      label: '1 hour',
      ttl: SECONDS_PER_HOUR,
    },
    {
      value: DatabaseBranchExpiry.Day,
      label: '24 hours',
      ttl: 24 * SECONDS_PER_HOUR,
    },
    {
      value: DatabaseBranchExpiry.Week,
      label: '7 days',
      ttl: 7 * 24 * SECONDS_PER_HOUR,
    },
    { value: DatabaseBranchExpiry.Never, label: 'Never', ttl: null },
  ]

export const DEFAULT_DATABASE_BRANCH_EXPIRY: DatabaseBranchExpiry =
  DatabaseBranchExpiry.Never

export const DatabaseBranchStatus = {
  Creating: 'creating',
  Running: 'running',
  Sleeping: 'sleeping',
} as const

export type DatabaseBranchStatus =
  (typeof DatabaseBranchStatus)[keyof typeof DatabaseBranchStatus]

export const DATABASE_BRANCH_STATUS_LABELS: Record<
  DatabaseBranchStatus,
  string
> = {
  creating: 'Creating',
  running: 'Running',
  sleeping: 'Sleeping',
}

export type DatabaseBranchPricing = {
  storageOverageRate: number
  hourlyPrice: number
  includedHours: number
  allowanceScope: BillingUsageScope
}

export type DatabaseBranchCost = {
  storageMonthlyUsd: number
  computeHourlyUsd: number
  accruesCompute: boolean
}

export function databaseBranchExpiryTtl(
  expiry: DatabaseBranchExpiry,
): number | null {
  return (
    DATABASE_BRANCH_EXPIRY_OPTIONS.find((option) => option.value === expiry)
      ?.ttl ?? null
  )
}

export function isValidDatabaseBranchName(name: string): boolean {
  return (
    name.length <= DATABASE_BRANCH_NAME_MAX_LENGTH &&
    DATABASE_BRANCH_NAME_PATTERN.test(name)
  )
}

export function databaseBranchStatus(
  status: string | null | undefined,
): DatabaseBranchStatus {
  switch (status) {
    case DatabaseBranchStatus.Creating:
      return DatabaseBranchStatus.Creating
    case DatabaseBranchStatus.Sleeping:
      return DatabaseBranchStatus.Sleeping
    default:
      return DatabaseBranchStatus.Running
  }
}

export function isDatabaseBranchConnectable(
  status: DatabaseBranchStatus,
): boolean {
  return status !== DatabaseBranchStatus.Creating
}

export function hasCreatingDatabaseBranches(
  branches: readonly Pick<Models.DedicatedDatabaseBranch, 'status'>[],
): boolean {
  return branches.some(
    (branch) =>
      databaseBranchStatus(branch.status) === DatabaseBranchStatus.Creating,
  )
}

export function databaseBranchExpiresAt(
  expiresAt: number | null | undefined,
): Date | null {
  if (expiresAt == null || !Number.isFinite(expiresAt) || expiresAt <= 0) {
    return null
  }
  return new Date(expiresAt * 1_000)
}

export function databaseBranchPricing(
  plan: Models.BillingPlan | null | undefined,
  specification: Models.DedicatedDatabaseSpecification | null | undefined,
): DatabaseBranchPricing {
  const { included, hourlyPrice } = getDatabaseBranchHoursPlan(plan)
  return {
    storageOverageRate: specification?.storageOverageRate ?? 0,
    hourlyPrice,
    includedHours: included,
    allowanceScope: databaseBranchHoursAllowanceScope(plan),
  }
}

export function describeDatabaseBranchPricing(
  pricing: DatabaseBranchPricing,
  t: Translator = translate,
): string {
  const description =
    pricing.allowanceScope === BillingUsageScope.Project
      ? t(
          'Branch compute is {price} per hour, with {included} hours included per project each month. Storage is billed per GB-month at the overage rate.',
        )
      : t(
          'Branch compute is {price} per hour, with {included} hours included across the organization each month. Storage is billed per GB-month at the overage rate.',
        )
  return description
    .replace('{price}', formatDatabaseBranchHourlyPrice(pricing.hourlyPrice))
    .replace('{included}', pricing.includedHours.toLocaleString('en-US'))
}

export function estimateDatabaseBranchCost(
  status: DatabaseBranchStatus,
  storageGb: number,
  pricing: DatabaseBranchPricing,
): DatabaseBranchCost {
  const accruesCompute = status === DatabaseBranchStatus.Running
  return {
    storageMonthlyUsd: Math.max(0, storageGb) * pricing.storageOverageRate,
    computeHourlyUsd: accruesCompute ? pricing.hourlyPrice : 0,
    accruesCompute,
  }
}

export function formatDatabaseBranchHourlyPrice(amountUsd: number): string {
  const price = new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    minimumFractionDigits: 2,
    maximumFractionDigits: 3,
  }).format(Math.max(0, amountUsd))
  return price
}

export function formatDatabaseBranchMonthlyPrice(amountUsd: number): string {
  const price = new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(Math.max(0, amountUsd))
  return price
}

export type PendingDatabaseBranch = {
  name: string
  createdAt: number
}

export function unlistedDatabaseBranches(
  pending: readonly PendingDatabaseBranch[],
  branches: readonly Pick<Models.DedicatedDatabaseBranch, 'branchName'>[],
  now: number,
): PendingDatabaseBranch[] {
  const listed = new Set(branches.map((branch) => branch.branchName))
  return pending.filter(
    (branch) =>
      !listed.has(branch.name) &&
      now - branch.createdAt < DATABASE_BRANCH_PENDING_TIMEOUT_MS,
  )
}

export function databaseBranchesRefetchInterval(pending: boolean): number {
  return pending
    ? DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS
    : DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS
}

export const DatabaseBranchesView = {
  List: 'list',
  Empty: 'empty',
  Error: 'error',
} as const

export type DatabaseBranchesView =
  (typeof DatabaseBranchesView)[keyof typeof DatabaseBranchesView]

export function databaseBranchesView({
  isLoading,
  isError,
  rows,
}: {
  isLoading: boolean
  isError: boolean
  rows: number
}): DatabaseBranchesView {
  if (rows > 0 || isLoading) return DatabaseBranchesView.List
  return isError ? DatabaseBranchesView.Error : DatabaseBranchesView.Empty
}
