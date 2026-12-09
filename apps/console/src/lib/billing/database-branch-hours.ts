import type { Models } from '@appwrite.io/console'
import type {
  BillingProjectResourceItem,
  BillingProjectResourceMapping,
} from '@/lib/billing/project-breakdown-resources'
import { translate } from '@/lib/i18n/translate'

export const DATABASE_BRANCH_HOURS_RESOURCE_ID = 'databaseBranchHours'

export const SECONDS_PER_HOUR = 3_600

const DEFAULT_CURRENCY = 'USD'

export const BillingUsageScope = {
  Organization: 'organization',
  Project: 'project',
} as const

export type BillingUsageScope =
  (typeof BillingUsageScope)[keyof typeof BillingUsageScope]

export const DATABASE_BRANCH_HOURS_RESOURCE: BillingProjectResourceMapping = {
  name: 'Database branch hours',
  format: 'number',
  planKey: DATABASE_BRANCH_HOURS_RESOURCE_ID,
  category: 'dedicated-databases',
  showOnlyWhenUsed: true,
}

export type DatabaseBranchHoursPlan = {
  included: number
  hourlyPrice: number
  currency: string
}

export type DatabaseBranchHoursBilling = {
  used: number
  included: number
  overageHours: number
  hourlyPrice: number
  overageCost: number
  currency: string
}

function toHours(value: number | null | undefined): number {
  return typeof value === 'number' && Number.isFinite(value)
    ? Math.max(0, value)
    : 0
}

export function databaseBranchHoursFromSeconds(
  seconds: number | null | undefined,
): number {
  return toHours(seconds) / SECONDS_PER_HOUR
}

export function getDatabaseBranchHoursPlan(
  plan: Models.BillingPlan | null | undefined,
): DatabaseBranchHoursPlan {
  const pricing = plan?.usage?.databaseBranchHours
  return {
    included: toHours(plan?.databaseBranchHours),
    hourlyPrice: toHours(pricing?.price),
    currency: pricing?.currency || DEFAULT_CURRENCY,
  }
}

export function getDatabaseBranchHoursBilling(
  hours: number,
  plan: Models.BillingPlan | null | undefined,
): DatabaseBranchHoursBilling {
  const used = toHours(hours)
  const { included, hourlyPrice, currency } = getDatabaseBranchHoursPlan(plan)
  const overageHours = Math.ceil(Math.max(0, used - included))
  return {
    used,
    included,
    overageHours,
    hourlyPrice,
    overageCost: overageHours * hourlyPrice,
    currency,
  }
}

export function formatDatabaseBranchHours(hours: number): string {
  const value = toHours(hours)
  if (value >= 1_000) return `${(value / 1_000).toFixed(1)}K`
  if (value >= 100) return Math.round(value).toLocaleString('en-US')
  if (value >= 10) return value.toFixed(1).replace(/\.0$/, '')
  return value.toFixed(2).replace(/\.?0+$/, '')
}

function formatPrice(
  amount: number,
  currency: string,
  maximumFractionDigits: number,
): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency,
    minimumFractionDigits: 2,
    maximumFractionDigits,
  }).format(amount)
}

export function databaseBranchHoursAllowanceScope(
  plan: Models.BillingPlan | null | undefined,
): BillingUsageScope {
  return plan?.usagePerProject === true
    ? BillingUsageScope.Project
    : BillingUsageScope.Organization
}

function allowanceTemplate(allowanceScope: BillingUsageScope): string {
  return allowanceScope === BillingUsageScope.Project
    ? translate(
        'Hours database branches ran this billing period. Your plan includes {included} hours per project, then {price} per hour.',
      )
    : translate(
        'Hours database branches ran this billing period. Your plan includes {included} hours across the organization, then {price} per hour.',
      )
}

export function describeDatabaseBranchHours(
  billing: DatabaseBranchHoursBilling,
  allowanceScope: BillingUsageScope,
): string {
  const price = formatPrice(billing.hourlyPrice, billing.currency, 4)
  const allowance =
    billing.included > 0
      ? allowanceTemplate(allowanceScope)
          .replace('{included}', formatDatabaseBranchHours(billing.included))
          .replace('{price}', price)
      : translate(
          'Hours database branches ran this billing period, at {price} per hour.',
        ).replace('{price}', price)
  if (billing.overageHours === 0) return allowance
  const overage = translate(
    '{hours} hours beyond the allowance, estimated at {cost}.',
  )
    .replace('{hours}', billing.overageHours.toLocaleString('en-US'))
    .replace('{cost}', formatPrice(billing.overageCost, billing.currency, 2))
  return `${allowance} ${overage}`
}

export function databaseBranchHoursAllowanceApplies(
  plan: Models.BillingPlan | null | undefined,
  scope: BillingUsageScope,
): boolean {
  return databaseBranchHoursAllowanceScope(plan) === scope
}

export function getDatabaseBranchHoursUsage(
  seconds: number,
  plan: Models.BillingPlan | null | undefined,
  scope: BillingUsageScope,
): Pick<
  BillingProjectResourceItem,
  'usage' | 'usageLabel' | 'usageDescription'
> &
  Partial<Pick<BillingProjectResourceItem, 'limit' | 'showLimit'>> {
  const hours = databaseBranchHoursFromSeconds(seconds)
  const usageLabel = formatDatabaseBranchHours(hours)
  if (!databaseBranchHoursAllowanceApplies(plan, scope)) {
    return {
      usage: hours,
      usageLabel,
      usageDescription: translate(
        'Hours database branches in this project ran this billing period. The plan allowance applies to the whole organization.',
      ),
      limit: null,
      showLimit: false,
    }
  }
  return {
    usage: hours,
    usageLabel,
    usageDescription: describeDatabaseBranchHours(
      getDatabaseBranchHoursBilling(hours, plan),
      databaseBranchHoursAllowanceScope(plan),
    ),
  }
}
