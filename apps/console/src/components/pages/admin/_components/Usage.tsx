import type { ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import {
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
} from 'recharts'
import {
  SeriesChartXAxis,
  UsageChartYAxis,
} from '@/components/global/shared/ChartXAxis'
import { UsageLimitRow } from '@/components/pages/organizations/$orgId/overview/_components/UsageLimits'
import { RESOURCE_CARD_BASE_CLASSNAME } from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { Skeleton } from '@/components/ui/skeleton'
import { TooltipProvider } from '@/components/ui/tooltip'
import type { UsageLimit } from '@/lib/billing/usage-limits'
import { CHART_ANIMATION_DISABLED } from '@/lib/usage/chart-animation'
import { USAGE_CHART_MARGIN } from '@/lib/usage/chart-layout'
import {
  createCompactBytesAxisTickFormatter,
  createCompactCountAxisTickFormatter,
  createGbHoursAxisTickFormatter,
  formatCompactBytes,
  formatCompactCount,
  formatGbHoursTotal,
} from '@/lib/usage/format-metric'
import { cn } from '@/lib/utils'
import { Panel } from './Cells'

/** How a usage value reads: a count, bytes, or compute in GB-hours. */
export type UsageFormat = 'count' | 'bytes' | 'gbHours'

/** Compact for figures (`1.2M`, `3.4 GB`); `exact` for tooltips. */
export function formatUsage(value: number, format: UsageFormat, exact = false) {
  if (format === 'bytes') return formatCompactBytes(value, { compact: false })
  if (format === 'gbHours') return formatGbHoursTotal(value)
  return exact ? Math.round(value).toLocaleString() : formatCompactCount(value)
}

const AXIS_FORMATTERS: Record<UsageFormat, (max: number) => (value: number) => string> = {
  count: createCompactCountAxisTickFormatter,
  bytes: createCompactBytesAxisTickFormatter,
  gbHours: createGbHoursAxisTickFormatter,
}

export type DailyPoint = { day: string; count: number }

const DAY_MS = 24 * 60 * 60 * 1000

/**
 * One point a day for `days` UTC days from `from`. Events (the default) are
 * summed by day, zero where nothing was recorded. A `level` (a gauge such as
 * users or storage) takes the day's last value and keeps the previous day's
 * where none was recorded.
 */
export function dailySeries(
  from: string,
  days: number,
  values: { date?: string | null; value: number }[],
  { level = false }: { level?: boolean } = {},
): DailyPoint[] {
  const start = new Date(from)
  start.setUTCHours(0, 0, 0, 0)
  const byDay = new Map<string, number>()
  for (const { date, value } of [...values].sort((a, b) =>
    (a.date ?? '').localeCompare(b.date ?? ''),
  )) {
    if (!date) continue
    const day = new Date(date).toISOString().slice(0, 10)
    byDay.set(day, level ? value : (byDay.get(day) ?? 0) + value)
  }
  let previous = 0
  return Array.from({ length: days }, (_, index) => {
    const day = new Date(start.getTime() + index * DAY_MS).toISOString().slice(0, 10)
    const count = byDay.get(day) ?? (level ? previous : 0)
    previous = count
    return { day, count }
  })
}

const CHART_HEIGHT = 200

/**
 * A point's day in words. A bare `YYYY-MM-DD` is a UTC day (usage), read
 * in UTC so it keeps its date; a full timestamp is a local day.
 */
function dayLabel(day: string, options: Intl.DateTimeFormatOptions) {
  return new Date(day).toLocaleDateString(undefined, {
    ...options,
    timeZone: day.length === 10 ? 'UTC' : undefined,
  })
}

/** One bar a day, today last. */
export function DailyChart({
  title,
  description,
  unit,
  points,
  isError,
  summary,
  format = 'count',
  formatValue = (value) => formatUsage(value, format, true),
  height = CHART_HEIGHT,
}: {
  title: string
  description: string
  /** What the chart shows, for its error. */
  unit: string
  points: DailyPoint[] | undefined
  isError: boolean
  /** At the top right once the points are in, a skeleton until then. */
  summary?: ReactNode
  format?: UsageFormat
  /** A bar's value in its tooltip. */
  formatValue?: (value: number) => string
  height?: number
}) {
  const data = points ?? []
  const labels = data.map((point) => dayLabel(point.day, { month: 'short', day: 'numeric' }))

  return (
    <Panel
      title={title}
      description={description}
      action={
        summary === undefined ? undefined : (
          <span className="flex h-5 shrink-0 items-center text-[13px] tabular-nums text-muted-foreground">
            {points ? summary : <Skeleton className="h-4 w-24" />}
          </span>
        )
      }
    >
      <div style={{ height }}>
        {isError ? (
          <p className="flex h-full items-center justify-center text-[13px] text-muted-foreground">
            Could not load {unit}.
          </p>
        ) : !points ? (
          <Skeleton className="h-full w-full" />
        ) : (
          <ResponsiveContainer width="100%" height="100%">
            <BarChart data={data} margin={USAGE_CHART_MARGIN}>
              <CartesianGrid vertical={false} stroke="var(--border)" />
              <SeriesChartXAxis pointCount={data.length} labels={labels} />
              <UsageChartYAxis
                allowDecimals={format !== 'count'}
                tickFormatter={AXIS_FORMATTERS[format](
                  Math.max(...data.map((point) => point.count), 1),
                )}
              />
              <Tooltip
                cursor={{ fill: 'var(--accent)' }}
                content={({ active, payload }) => {
                  const point = payload?.[0]?.payload as DailyPoint | undefined
                  if (!active || !point) return null
                  return (
                    <div className="rounded-lg border border-border bg-popover px-3 py-2.5">
                      <p className="mb-1 text-[12px] font-medium text-foreground">
                        {dayLabel(point.day, { weekday: 'short', month: 'short', day: 'numeric' })}
                      </p>
                      <div className="flex items-center justify-between gap-6">
                        <span className="text-[11px] text-muted-foreground">{title}</span>
                        <span className="text-[12px] font-medium tabular-nums text-foreground">
                          {formatValue(point.count)}
                        </span>
                      </div>
                    </div>
                  )
                }}
              />
              <Bar
                dataKey="count"
                fill="var(--chart-brand)"
                radius={[4, 4, 0, 0]}
                maxBarSize={18}
                {...CHART_ANIMATION_DISABLED}
              />
            </BarChart>
          </ResponsiveContainer>
        )}
      </div>
    </Panel>
  )
}

export type UsageFigure = {
  label: string
  /** `undefined` while loading, `null` when the source has no such figure. */
  value: number | null | undefined
  format: UsageFormat
  context?: string
}

/**
 * Usage figures in a grid: cards on a usage page, plain cells inside a
 * panel (`plain`).
 */
export function UsageFigures({
  figures,
  isError,
  plain = false,
}: {
  figures: UsageFigure[]
  isError: boolean
  plain?: boolean
}) {
  return (
    <dl
      className={cn(
        'grid grid-cols-2 @xl/admin:grid-cols-3 @3xl/admin:grid-cols-5',
        plain ? 'gap-x-6 gap-y-4' : 'gap-3',
      )}
    >
      {figures.map((figure) => (
        <div
          key={figure.label}
          className={cn('min-w-0', !plain && cn(RESOURCE_CARD_BASE_CLASSNAME, 'px-4 py-4'))}
        >
          <dt className="truncate text-[13px] text-muted-foreground" title={figure.label}>
            {figure.label}
          </dt>
          <dd
            className={cn(
              'mt-1 flex items-center font-semibold tabular-nums text-foreground',
              plain ? 'h-6 text-[18px]' : 'h-8 text-[24px]',
            )}
          >
            {isError || figure.value === null ? (
              <span className="text-muted-foreground">—</span>
            ) : figure.value === undefined ? (
              <Skeleton className={plain ? 'h-5 w-14' : 'h-6 w-16'} />
            ) : (
              formatUsage(figure.value, figure.format)
            )}
          </dd>
          {figure.context ? (
            <dd className="mt-0.5 truncate text-[12px] text-muted-foreground">{figure.context}</dd>
          ) : null}
        </div>
      ))}
    </dl>
  )
}

/** Usage against the plan's limits, closest to the limit first. */
export function UsageLimitRows({ limits, columns = 1 }: { limits: UsageLimit[]; columns?: 1 | 2 }) {
  return (
    <TooltipProvider delayDuration={0}>
      <ul className={cn('grid gap-x-8 gap-y-3', columns === 2 && '@3xl/admin:grid-cols-2')}>
        {limits.map((limit) => (
          <UsageLimitRow key={limit.resourceId} limit={limit} />
        ))}
      </ul>
    </TooltipProvider>
  )
}

/** A Console usage metric's points, summed. */
export function sumMetric(metrics: Models.Metric[] | null | undefined) {
  return (metrics ?? []).reduce((sum, metric) => sum + metric.value, 0)
}
