import { Query } from '@appwrite.io/console'
import type { DateRange } from 'react-day-picker'
import { sdk } from '@/lib/appwrite/sdk'
import type { Alert, MonitorSeverity } from '@/lib/appwrite/monitors'
import { UNLIMITED_LOG_RETENTION_HOURS } from '@/lib/date-range-retention'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import {
  computeChangePercent,
  fillChartPointsGaps,
  resolveOverviewUsagePeriod,
  type UsageChartInterval,
  type UsageChartPoint,
} from '@/lib/usage/usage-events-common'

/** Alerts read per request while filling the chart. */
const PAGE_LIMIT = 500

/** Pages read at most, so a monitor that flaps all week still draws quickly. */
const MAX_PAGES = 10

/** One time bucket: how many alerts opened in it, per level. */
export type AlertsFiredPoint = UsageChartPoint & Record<MonitorSeverity, number>

export interface AlertsFiredChartOverview {
  total: number
  changePercent: number
  chartPoints: AlertsFiredPoint[]
}

/**
 * The alerts the project's monitors opened in the range, bucketed by the level
 * each one opened with. Read from the alerts themselves, as the `alerts.fired`
 * counter has no level, so the chart counts the same alerts as the feed below it.
 */
export async function fetchProjectAlertsFiredOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
): Promise<AlertsFiredChartOverview> {
  // Alerts are kept as long as the project, not for the usage log's retention.
  const { from, to, previousFrom, previousTo } = resolveOverviewUsagePeriod(
    dateRange,
    interval,
    UNLIMITED_LOG_RETENTION_HOURS,
  )
  const alerts = sdk.forProject(projectId).alerts
  const between = (start: Date, end: Date) => [
    Query.greaterThanEqual('$createdAt', start.toISOString()),
    Query.lessThan('$createdAt', end.toISOString()),
  ]

  const [current, previous] = await Promise.all([
    (async () => {
      const found: Alert[] = []
      let total = 0
      let cursor: string | undefined
      for (let page = 0; page < MAX_PAGES; page++) {
        const response = await alerts.list({
          queries: [
            ...between(from, to),
            Query.orderDesc('$createdAt'),
            Query.limit(PAGE_LIMIT),
            ...(cursor ? [Query.cursorAfter(cursor)] : []),
          ],
          total: page === 0,
        })
        const batch = (response.alerts ?? []) as Alert[]
        if (page === 0) total = response.total
        found.push(...batch)
        if (batch.length < PAGE_LIMIT) break
        cursor = batch[batch.length - 1].$id
      }
      return { found, total: Math.max(total, found.length) }
    })(),
    alerts.list({
      queries: [...between(previousFrom, previousTo), Query.limit(1)],
    }),
  ])

  const byLevel: Record<MonitorSeverity, Map<string, number>> = {
    info: new Map(),
    warning: new Map(),
    error: new Map(),
    critical: new Map(),
  }
  for (const alert of current.found) {
    // Alerts from before levels carry none and read as warning, as the server does.
    const level = byLevel[alert.severity] ?? byLevel.warning
    level.set(alert.$createdAt, (level.get(alert.$createdAt) ?? 0) + 1)
  }
  const series = {
    info: fillChartPointsGaps(byLevel.info, from, to, interval),
    warning: fillChartPointsGaps(byLevel.warning, from, to, interval),
    error: fillChartPointsGaps(byLevel.error, from, to, interval),
    critical: fillChartPointsGaps(byLevel.critical, from, to, interval),
  }
  const chartPoints = series.warning.map((point, index) => {
    const info = series.info[index].total
    const warning = point.total
    const error = series.error[index].total
    const critical = series.critical[index].total
    return {
      date: point.date,
      day: point.day,
      total: info + warning + error + critical,
      info,
      warning,
      error,
      critical,
    }
  })

  return {
    total: current.total,
    chartPoints,
    changePercent: computeChangePercent(current.total, previous.total),
  }
}
