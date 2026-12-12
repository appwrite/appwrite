import type { Models } from '@appwrite.io/console'
import {
  BillingUsageScope,
  databaseBranchHoursAllowanceScope,
  getDatabaseBranchHoursPlan,
  SECONDS_PER_HOUR,
} from '@/lib/billing/database-branch-hours'
import { translate, type Translator } from '@/lib/i18n/translate'

export const DATABASE_BRANCH_NAME_MAX_LENGTH = 36

const DATABASE_BRANCH_NAME_ALPHANUMERICS: ReadonlySet<string> = new Set(
  'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789',
)

const DATABASE_BRANCH_NAME_SEPARATORS: ReadonlySet<string> = new Set('._-')

export const DATABASE_BRANCH_PENDING_POLL_INTERVAL_MS = 5_000

export const DATABASE_BRANCH_STATUS_POLL_INTERVAL_MS = 30_000

const MS_PER_MINUTE = 60 * 1_000

export const DATABASE_BRANCH_PENDING_TIMEOUT_MS = 10 * MS_PER_MINUTE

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

function isDatabaseBranchNameAlphanumeric(character: string): boolean {
  return DATABASE_BRANCH_NAME_ALPHANUMERICS.has(character)
}

function isDatabaseBranchNameCharacter(character: string): boolean {
  return (
    isDatabaseBranchNameAlphanumeric(character) ||
    DATABASE_BRANCH_NAME_SEPARATORS.has(character)
  )
}

export function isValidDatabaseBranchName(name: string): boolean {
  return (
    name.length > 0 &&
    name.length <= DATABASE_BRANCH_NAME_MAX_LENGTH &&
    isDatabaseBranchNameAlphanumeric(name.charAt(0)) &&
    isDatabaseBranchNameAlphanumeric(name.charAt(name.length - 1)) &&
    Array.from(name).every(isDatabaseBranchNameCharacter)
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
  branches: readonly { status?: string | null }[],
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
  expiresAt: number | null
}

export type SettledDatabaseBranches = {
  waiting: PendingDatabaseBranch[]
  expired: PendingDatabaseBranch[]
}

type ListedDatabaseBranch = Pick<
  Models.DedicatedDatabaseBranch,
  'branchId' | 'branchName'
>

export function pendingDatabaseBranch(
  name: string,
  ttl: number | null,
  now: number,
): PendingDatabaseBranch {
  return {
    name,
    createdAt: now,
    expiresAt: ttl === null ? null : Math.floor(now / 1_000) + ttl,
  }
}

function listedDatabaseBranchNames(
  branches: readonly ListedDatabaseBranch[],
): Set<string> {
  return new Set(
    branches.flatMap((branch) => [branch.branchId, branch.branchName]),
  )
}

export function unlistedDatabaseBranches(
  pending: readonly PendingDatabaseBranch[],
  branches: readonly ListedDatabaseBranch[],
): PendingDatabaseBranch[] {
  const listed = listedDatabaseBranchNames(branches)
  return pending.filter((branch) => !listed.has(branch.name))
}

export function settlePendingDatabaseBranches(
  pending: readonly PendingDatabaseBranch[],
  branches: readonly ListedDatabaseBranch[],
  now: number,
): SettledDatabaseBranches {
  const unlisted = unlistedDatabaseBranches(pending, branches)
  return {
    waiting: unlisted.filter(
      (branch) => now - branch.createdAt < DATABASE_BRANCH_PENDING_TIMEOUT_MS,
    ),
    expired: unlisted.filter(
      (branch) => now - branch.createdAt >= DATABASE_BRANCH_PENDING_TIMEOUT_MS,
    ),
  }
}

export function pendingDatabaseBranchesDeadline(
  pending: readonly PendingDatabaseBranch[],
): number | null {
  if (pending.length === 0) return null
  return (
    Math.min(...pending.map((branch) => branch.createdAt)) +
    DATABASE_BRANCH_PENDING_TIMEOUT_MS
  )
}

export function describeExpiredDatabaseBranches(
  expired: readonly PendingDatabaseBranch[],
  t: Translator = translate,
): string {
  return t(
    '{names} did not appear in the list within {minutes} minutes. Creation may still finish, or it may have failed. Check again later, or create the branch again.',
  )
    .replace('{names}', expired.map((branch) => branch.name).join(', '))
    .replace(
      '{minutes}',
      String(DATABASE_BRANCH_PENDING_TIMEOUT_MS / MS_PER_MINUTE),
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
