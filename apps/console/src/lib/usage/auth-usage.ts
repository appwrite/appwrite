import type { DateRange } from 'react-day-picker'
import {
  formatCompactCount,
} from '@/lib/usage/format-metric'
import {
  computeChangePercent,
  fetchProjectUsageMetricSeriesOverview,
  sumUsageChartPoints,
  type FetchUsageOverviewOptions,
  type UsageChartInterval,
  type UsageChartPoint,
} from '@/lib/usage/usage-events-common'
import {
  fetchProjectUsageGaugeChartSeries,
  fetchProjectUsageGaugesChartOverview,
} from '@/lib/usage/usage-gauges-common'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import { getUsageChartLatestValue } from '@/lib/usage/database-usage'
import { DEFAULT_USAGE_LOG_RETENTION_HOURS } from '@/lib/usage/usage-log-retention'

/** Monthly active users (gauge snapshot per interval). */
export const AUTH_MAU_GAUGE_METRIC = 'users.mau' as const

/** Weekly active users (gauge snapshot per interval). */
export const AUTH_WAU_GAUGE_METRIC = 'users.wau' as const

/** Daily active users (gauge snapshot per interval). */
export const AUTH_DAU_GAUGE_METRIC = 'users.dau' as const

export type AuthActiveUsersGaugeMetric =
  | typeof AUTH_MAU_GAUGE_METRIC
  | typeof AUTH_WAU_GAUGE_METRIC
  | typeof AUTH_DAU_GAUGE_METRIC

/** Phone OTP verification attempts (event counter). */
export const AUTH_OTP_EVENT_METRIC = 'auth.method.phone' as const

/** Auth emails sent through Appwrite's own SMTP server (event counter). */
export const AUTH_EMAIL_EVENT_METRIC = 'auth.method.email' as const

/** Total registered users (gauge); sign-up chart uses per-interval growth. */
export const AUTH_USERS_GAUGE_METRIC = 'users' as const

export type AuthUsageChartPoint = UsageChartPoint

export interface AuthUsageChartOverview {
  changePercent: number
  chartPoints: AuthUsageChartPoint[]
}

export const AUTH_MAU_DESCRIPTION =
  'Rolling monthly active user count over time. Each point is the MAU snapshot at that moment, not new users in that interval. MAU beyond your plan limit may incur additional charges.'

export const AUTH_WAU_DESCRIPTION =
  'Rolling weekly active user count over time. Each point is the count of users active since the start of the day 7 days earlier, not new users in that interval.'

export const AUTH_DAU_DESCRIPTION =
  'Daily active user count over time. Each point is the count of users active since the start of the previous day, not new users in that interval.'

export const AUTH_OTP_DESCRIPTION =
  'Phone OTP verification attempts during the selected period. Each SMS or voice OTP sent counts toward your plan limit.'

export const AUTH_EMAIL_DESCRIPTION =
  "Authentication emails sent by Appwrite during the selected period, such as sign-in codes and links, verification and recovery emails, and team invitations. Emails sent through a custom SMTP server aren't counted."

export const AUTH_SIGNUPS_DESCRIPTION =
  'New user registrations during the selected period. Net growth in total registered users (account deletions reduce this count).'

export const AUTH_DOCS_HREF = '/docs/products/auth'

export function formatAuthMauTotal(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthMauValue(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthOtpTotal(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthOtpValue(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthEmailTotal(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthEmailValue(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthSignupsTotal(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatAuthSignupsValue(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export {
  formatCompactCountAxis as formatAuthCountAxisValue,
} from '@/lib/usage/format-metric'

export { sumUsageChartPoints } from '@/lib/usage/usage-events-common'

/** Net change in a cumulative gauge series across the chart window. */
export function getUsageChartPeriodDelta(points: UsageChartPoint[]): number {
  if (points.length === 0) return 0
  if (points.length === 1) return Math.max(0, points[0].total)
  const first = points[0].total
  const last = points[points.length - 1].total
  return Math.max(0, last - first)
}

/** Per-interval new users from a cumulative total-users gauge series. */
export function toIncrementalGaugeChartPoints(
  points: UsageChartPoint[],
  baselineTotal = 0,
): UsageChartPoint[] {
  if (points.length === 0) return []

  return points.map((point, index) => {
    const previousTotal =
      index === 0 ? baselineTotal : points[index - 1].total
    return {
      ...point,
      total: Math.max(0, point.total - previousTotal),
    }
  })
}

/** Active users (MAU, WAU or DAU) time series from usage.listGauges. */
export async function fetchProjectAuthMauOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
  metric: AuthActiveUsersGaugeMetric = AUTH_MAU_GAUGE_METRIC,
): Promise<AuthUsageChartOverview> {
  const logRetentionHours =
    options?.logRetentionHours ?? DEFAULT_USAGE_LOG_RETENTION_HOURS

  const overview = await fetchProjectUsageGaugesChartOverview(
    projectId,
    dateRange,
    [metric],
    interval,
    options?.queries,
    logRetentionHours,
  )

  return {
    changePercent: overview.changePercent,
    chartPoints: overview.chartPoints,
  }
}

/** Phone OTP attempts from usage.listEvents. */
export async function fetchProjectAuthOtpOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<AuthUsageChartOverview> {
  const overview = await fetchProjectUsageMetricSeriesOverview(
    projectId,
    AUTH_OTP_EVENT_METRIC,
    dateRange,
    interval,
    [],
    0,
    options,
  )

  return {
    changePercent: overview.changePercent,
    chartPoints: overview.chartPoints,
  }
}

/** Auth emails sent from usage.listEvents. */
export async function fetchProjectAuthEmailOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<AuthUsageChartOverview> {
  const overview = await fetchProjectUsageMetricSeriesOverview(
    projectId,
    AUTH_EMAIL_EVENT_METRIC,
    dateRange,
    interval,
    [],
    0,
    options,
  )

  return {
    changePercent: overview.changePercent,
    chartPoints: overview.chartPoints,
  }
}

/** Sign-ups derived from total-users gauge growth per interval. */
export async function fetchProjectAuthSignupsOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<AuthUsageChartOverview> {
  const logRetentionHours =
    options?.logRetentionHours ?? DEFAULT_USAGE_LOG_RETENTION_HOURS

  const { chartPoints, previousChartPoints } =
    await fetchProjectUsageGaugeChartSeries(
      projectId,
      dateRange,
      [AUTH_USERS_GAUGE_METRIC],
      interval,
      options?.queries,
      logRetentionHours,
    )

  const previousBaseline =
    previousChartPoints.length > 0
      ? previousChartPoints[previousChartPoints.length - 1].total
      : 0
  const incrementalCurrent = toIncrementalGaugeChartPoints(
    chartPoints,
    previousBaseline,
  )
  const incrementalPrevious = toIncrementalGaugeChartPoints(previousChartPoints)

  return {
    chartPoints: incrementalCurrent,
    changePercent: computeChangePercent(
      sumUsageChartPoints(incrementalCurrent),
      sumUsageChartPoints(incrementalPrevious),
    ),
  }
}

export function getAuthMauDisplayTotal(points: UsageChartPoint[]): number {
  return getUsageChartLatestValue(points)
}

export function getAuthSignupsDisplayTotal(points: UsageChartPoint[]): number {
  return sumUsageChartPoints(points)
}
