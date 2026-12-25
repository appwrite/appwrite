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
import { Panel, REVEAL_CLASSNAME } from './Cells'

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

/** A day's value, or an hour's in an hourly chart, from its start. */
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

/** Room for the last date under a narrow last bar, which it is centered on. */
const CHART_MARGIN = { ...USAGE_CHART_MARGIN, right: 8 }

/**
 * A point's day or hour in words. A bare `YYYY-MM-DD` is a UTC day (usage),
 * read in UTC so it keeps its date; a full timestamp is a local day or hour.
 */
function pointLabel(day: string, options: Intl.DateTimeFormatOptions) {
  return new Date(day).toLocaleString(undefined, {
    ...options,
    timeZone: day.length === 10 ? 'UTC' : undefined,
  })
}

const DATE: Intl.DateTimeFormatOptions = { month: 'short', day: 'numeric' }
const TIME: Intl.DateTimeFormatOptions = { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }

/** One bar a day, today last; or one an hour, the current hour last. */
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
  hourly = false,
  maxTicks,
}: {
  title: string
  description: string
  /** What the chart shows, for its error. */
  unit: string
  points: DailyPoint[] | undefined
  isError: boolean
  /** At the top right once the points are in. */
  summary?: ReactNode
  format?: UsageFormat
  /** A bar's value in its tooltip. */
  formatValue?: (value: number) => string
  height?: number
  hourly?: boolean
  /** Labels under the bars, for a narrow chart. */
  maxTicks?: number
}) {
  const data = points ?? []
  const labels = data.map((point) => pointLabel(point.day, hourly ? TIME : DATE))

  return (
    <Panel
      title={title}
      description={description}
      action={
        summary === undefined ? undefined : (
          <span className="flex h-5 shrink-0 items-center text-[13px] tabular-nums text-muted-foreground">
            {points ? <span className={REVEAL_CLASSNAME}>{summary}</span> : null}
          </span>
        )
      }
    >
      <div style={{ height }}>
        {isError ? (
          <p className="flex h-full items-center justify-center text-[13px] text-muted-foreground">
            Could not load {unit}.
          </p>
        ) : !points ? null : (
          <ResponsiveContainer width="100%" height="100%" className={REVEAL_CLASSNAME}>
            <BarChart data={data} margin={CHART_MARGIN}>
              <CartesianGrid strokeDasharray="3 3" stroke="var(--border)" vertical={false} />
              <SeriesChartXAxis pointCount={data.length} labels={labels} maxTicks={maxTicks} />
              <UsageChartYAxis
                allowDecimals={format !== 'count'}
                tickFormatter={AXIS_FORMATTERS[format](
                  Math.max(...data.map((point) => point.count), 1),
                )}
              />
              <Tooltip
                cursor={{ fill: 'var(--accent)', stroke: 'none' }}
                content={({ active, payload }) => {
                  const point = payload?.[0]?.payload as DailyPoint | undefined
                  if (!active || !point) return null
                  return (
                    <div className="rounded-lg border border-border bg-popover px-3 py-2.5">
                      <p className="mb-1 text-[12px] font-medium text-foreground">
                        {pointLabel(point.day, { weekday: 'short', ...DATE, ...(hourly ? TIME : {}) })}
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
            ) : figure.value === undefined ? null : (
              <span className={REVEAL_CLASSNAME}>{formatUsage(figure.value, figure.format)}</span>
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
