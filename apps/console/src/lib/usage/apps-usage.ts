import type { DateRange } from 'react-day-picker'
import { Query, type Models, type UsageRange } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import { formatCompactCount } from '@/lib/usage/format-metric'
import {
  computeChangePercent,
  type FetchUsageOverviewOptions,
  type UsageChartInterval,
  type UsageChartPoint,
} from '@/lib/usage/usage-events-common'
import {
  fetchProjectUsageGaugeChartSeriesByResourceType,
  fetchProjectUsageGaugesChartOverview,
} from '@/lib/usage/usage-gauges-common'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import { DEFAULT_USAGE_LOG_RETENTION_HOURS } from '@/lib/usage/usage-log-retention'

/** OAuth2 apps in the project (gauge snapshot). */
export const APPS_GAUGE_METRIC = 'apps' as const

/** Users who authorized an app (gauge snapshot, one row per app). */
export const APPS_USERS_GAUGE_METRIC = 'apps.users' as const

/** Organizations that installed an app (gauge snapshot, one row per app). */
export const APPS_INSTALLATIONS_GAUGE_METRIC = 'apps.installations' as const

const APP_RESOURCE_SERIES = [{ key: 'apps', resourceTypes: ['app'] }] as const

export interface AppsUsageChartOverview {
  changePercent: number
  chartPoints: UsageChartPoint[]
}

export interface AppInstallsOverview extends AppsUsageChartOverview {
  total: number
}

export const APPS_INSTALLS_DESCRIPTION =
  'Installs across your OAuth2 apps: organizations that installed an app plus users who authorized one.'

export const APPS_COUNT_DESCRIPTION = 'OAuth2 apps registered in your project.'

export const APPS_DOCS_HREF = '/docs/products/auth/oauth-server'

export function formatAppsCount(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export { getUsageChartLatestValue as getAppsDisplayTotal } from '@/lib/usage/database-usage'

/**
 * Installs are stored per app, so each gauge is read per app and summed. The
 * total adds users to installations, the same number the app shows. `appId`
 * narrows it to one app.
 */
export async function fetchProjectAppsInstallsOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
  appId?: string,
): Promise<AppsUsageChartOverview> {
  const logRetentionHours =
    options?.logRetentionHours ?? DEFAULT_USAGE_LOG_RETENTION_HOURS
  const queries = appId
    ? [...(options?.queries ?? []), Query.equal('resourceId', [appId])]
    : options?.queries

  const [users, installations] = await Promise.all(
    [APPS_USERS_GAUGE_METRIC, APPS_INSTALLATIONS_GAUGE_METRIC].map((metric) =>
      fetchProjectUsageGaugeChartSeriesByResourceType(
        projectId,
        dateRange,
        metric,
        APP_RESOURCE_SERIES,
        interval,
        queries,
        logRetentionHours,
      ),
    ),
  )

  const chartPoints = addPoints(
    users.chartPointsBySeries.get('apps') ?? [],
    installations.chartPointsBySeries.get('apps') ?? [],
  )
  const previousChartPoints = addPoints(
    users.previousChartPointsBySeries.get('apps') ?? [],
    installations.previousChartPointsBySeries.get('apps') ?? [],
  )

  return {
    changePercent: computeChangePercent(
      chartPoints.at(-1)?.total ?? 0,
      previousChartPoints.at(-1)?.total ?? 0,
    ),
    chartPoints,
  }
}

/**
 * A marketplace app's installs: organizations that installed it plus users
 * who authorized it. The range has no previous period, so the change compares
 * its first bucket with its last. Buckets before the first install are
 * zero-filled, including those from before recording began, so they are
 * dropped rather than drawn as growth from zero.
 */
export async function fetchAppInstallsOverview(
  appId: string,
  range: UsageRange,
): Promise<AppInstallsOverview> {
  return toAppInstallsOverview(
    await sdk.forConsole.apps.getUsage({ appId, range }),
  )
}

export function toAppInstallsOverview(
  usage: Models.UsageApp,
): AppInstallsOverview {
  const toPoints = (metrics: Models.Metric[]): UsageChartPoint[] =>
    metrics.map((metric) => ({
      date: metric.date,
      day: new Date(metric.date),
      total: metric.value,
    }))
  const points = addPoints(toPoints(usage.users), toPoints(usage.installations))
  const first = points.findIndex((point) => point.total > 0)
  const chartPoints = first > 0 ? points.slice(first) : points

  return {
    total: usage.installationsTotal + usage.usersTotal,
    changePercent: computeChangePercent(
      chartPoints.at(-1)?.total ?? 0,
      chartPoints[0]?.total ?? 0,
    ),
    chartPoints,
  }
}

export async function fetchProjectAppsCountOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<AppsUsageChartOverview> {
  const overview = await fetchProjectUsageGaugesChartOverview(
    projectId,
    dateRange,
    [APPS_GAUGE_METRIC],
    interval,
    options?.queries,
    options?.logRetentionHours ?? DEFAULT_USAGE_LOG_RETENTION_HOURS,
  )

  return {
    changePercent: overview.changePercent,
    chartPoints: overview.chartPoints,
  }
}

/** Both series share the same buckets, so points line up by index. */
function addPoints(
  a: UsageChartPoint[],
  b: UsageChartPoint[],
): UsageChartPoint[] {
  const longer = a.length >= b.length ? a : b
  return longer.map((point, index) => ({
    ...point,
    total: (a[index]?.total ?? 0) + (b[index]?.total ?? 0),
  }))
}
