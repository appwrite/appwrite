import { useMemo, useState } from 'react'
import { subHours } from 'date-fns'
import { useQuery } from '@tanstack/react-query'
import {
  errorsUsageQueryOptions,
  type ErrorsPeriod,
} from '@/lib/react-query/hooks'
import { computeChangePercent } from '@/lib/usage/usage-events-common'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { UsageTimeSeriesChartCard } from '@/components/pages/projects/$projectId/usage/_components/UsageTimeSeriesChartCard'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const TOGGLE_ITEM_CLASS =
  'h-full min-w-[3rem] px-3 text-[12px] font-medium text-muted-foreground hover:text-foreground data-[state=on]:bg-secondary data-[state=on]:text-secondary-foreground'

const PERIODS: { value: ErrorsPeriod; hours: number }[] = [
  { value: '24h', hours: 24 },
  { value: '7d', hours: 7 * 24 },
  { value: '30d', hours: 30 * 24 },
]

const formatCount = (value: number) => value.toLocaleString()

/** Error events over the chosen period: the project's, or one issue's. */
export function EventsChart({
  projectId,
  issueId,
}: {
  projectId: string
  issueId?: string
}) {
  const t = useT()
  const [period, setPeriod] = useState<ErrorsPeriod>('24h')
  const query = useQuery(errorsUsageQueryOptions(projectId, period, issueId))
  const dateRange = useMemo(() => {
    const to = new Date()
    const hours = PERIODS.find((option) => option.value === period)?.hours ?? 0
    return { from: subHours(to, hours), to }
  }, [period])
  const points = useMemo(
    () =>
      query.isError
        ? []
        : (query.data?.series ?? []).map((metric) => ({
            date: metric.date,
            day: new Date(metric.date),
            total: metric.value,
          })),
    [query.data, query.isError],
  )
  // The API has no previous period, so the second half of the range is compared with the first.
  const changePercent = useMemo(() => {
    const half = Math.floor(points.length / 2)
    const sum = (from: number, to: number) =>
      points.slice(from, to).reduce((total, point) => total + point.total, 0)
    return computeChangePercent(sum(half, points.length), sum(0, half))
  }, [points])
  const loading = getUsageChartLoadingProps(query, points)

  return (
    <UsageTimeSeriesChartCard
      title={t('Events')}
      description={
        issueId
          ? t('Events of this issue over the selected period.')
          : t('Error events your apps reported over the selected period.')
      }
      unitLabel={t('events')}
      chartGradientId={`errors-events-${issueId ?? projectId}`}
      total={query.isError ? 0 : (query.data?.total ?? 0)}
      changePercent={changePercent}
      changeComparison="vs first half of the period"
      chartPoints={points}
      isLoading={loading.isLoading}
      isRefreshing={loading.isRefreshing}
      isError={query.isError}
      error={query.error}
      errorTitle="Couldn't load events"
      errorMessage="We couldn't fetch usage data from the server. Check your connection and try again."
      formatTotal={formatCount}
      formatValue={formatCount}
      onRetry={() => void query.refetch()}
      dateRange={dateRange}
      chartInterval={period === '24h' ? '1h' : '1d'}
      emptyMessage="No events in this period"
      headerAction={
        <ToggleGroup
          type="single"
          variant="outline"
          value={period}
          onValueChange={(next) => {
            if (next) setPeriod(next as ErrorsPeriod)
          }}
          className="h-8 gap-0"
          aria-label={t('Date range')}
        >
          {PERIODS.map((option, index) => (
            <ToggleGroupItem
              key={option.value}
              value={option.value}
              className={cn(
                TOGGLE_ITEM_CLASS,
                '!rounded-none shadow-none',
                index === 0 && '!rounded-s-md',
                index === PERIODS.length - 1 && '!rounded-e-md',
                index !== 0 && '!border-s-0',
              )}
            >
              {t(option.value)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      }
    />
  )
}
