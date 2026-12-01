import type { DateRange } from 'react-day-picker'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import {
  computeChangePercent,
  fetchProjectUsageMetricSeriesOverview,
  sumUsageChartPoints,
  type UsageChartInterval,
  type UsageChartPoint,
} from '@/lib/usage/usage-events-common'

/** Alerts the project's monitors opened (event counter, one per firing). */
export const ALERTS_FIRED_EVENT_METRIC = 'alerts.fired' as const

export interface AlertsFiredChartOverview {
  changePercent: number
  chartPoints: UsageChartPoint[]
}

export async function fetchProjectAlertsFiredOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
): Promise<AlertsFiredChartOverview> {
  const overview = await fetchProjectUsageMetricSeriesOverview(
    projectId,
    ALERTS_FIRED_EVENT_METRIC,
    dateRange,
    interval,
    [],
    0,
  )

  return {
    chartPoints: overview.chartPoints,
    changePercent: computeChangePercent(
      sumUsageChartPoints(overview.chartPoints),
      sumUsageChartPoints(overview.previousChartPoints),
    ),
  }
}
