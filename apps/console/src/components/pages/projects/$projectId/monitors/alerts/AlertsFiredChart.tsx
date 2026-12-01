import { useState } from 'react'
import { subDays } from 'date-fns'
import type { DateRange } from 'react-day-picker'
import { UsageTimeSeriesChartCard } from '@/components/pages/projects/$projectId/usage/_components/UsageTimeSeriesChartCard'
import { useProjectAlertsFiredChart } from '@/lib/react-query/hooks'
import { formatCompactCount } from '@/lib/usage/format-metric'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { sumUsageChartPoints } from '@/lib/usage/usage-events-common'

const formatCount = (count: number) =>
  formatCompactCount(count, { compact: true })

/** How many alerts the project's monitors fired, hour by hour over the last week. */
export function AlertsFiredChart({ projectId }: { projectId: string }) {
  const [dateRange, setDateRange] = useState<DateRange | undefined>(() => {
    const now = new Date()
    return { from: subDays(now, 7), to: now }
  })
  const query = useProjectAlertsFiredChart(projectId, dateRange, '1h')
  const points = query.isError ? [] : (query.data?.chartPoints ?? [])
  const loading = getUsageChartLoadingProps(query, points)

  return (
    <UsageTimeSeriesChartCard
      title="Alerts fired"
      description="Alerts your monitors opened during the selected period. Each time a monitor starts firing counts as one alert."
      unitLabel="alerts"
      chartGradientId="alerts-fired-gradient"
      total={sumUsageChartPoints(points)}
      changePercent={query.data?.changePercent ?? 0}
      chartPoints={points}
      isLoading={loading.isLoading}
      isRefreshing={loading.isRefreshing}
      isError={query.isError}
      queryError={query.error}
      errorTitle="Couldn't load alerts usage"
      errorMessage="We couldn't fetch usage data from the server. Check your connection and try again."
      formatTotal={formatCount}
      formatValue={formatCount}
      onRetry={() => void query.refetch()}
      dateRange={dateRange}
      chartInterval="1h"
      onDateRangeChange={setDateRange}
      emptyMessage="No alerts fired in this period"
    />
  )
}
