import { useMemo, useState } from 'react'
import { startOfDay, subDays } from 'date-fns'
import type { DateRange } from 'react-day-picker'
import {
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  usePlotArea,
} from 'recharts'
import { AlertCircle, ZoomOut } from 'lucide-react'
import {
  UsageChartXAxis,
  UsageChartYAxis,
} from '@/components/global/shared/ChartXAxis'
import { ChartSeriesDot } from '@/components/global/shared/ChartSeriesDot'
import {
  OVERVIEW_CHART_HEIGHT,
  overviewChartPanelErrorClass,
} from '@/components/pages/projects/$projectId/overview/chart-panel'
import { UsageChartBrushReferenceArea } from '@/components/pages/projects/$projectId/usage/_components/UsageChartBrushReferenceArea'
import {
  UsageMetricCardFooter,
  UsageMetricCardShell,
} from '@/components/pages/projects/$projectId/usage/_components/UsageMetricCard'
import { UsageChartRefreshingOverlay } from '@/components/pages/projects/$projectId/usage/_components/UsageChartRefreshingOverlay'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useUsageChartBrushSelect } from '@/hooks/use-usage-chart-brush'
import type { MonitorSeverity } from '@/lib/appwrite/monitors'
import { formatLocalizedDate, getIntlLocale } from '@/lib/i18n/date-format'
import { localizeDigits } from '@/lib/i18n/currency'
import { useT } from '@/lib/i18n/translate'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import { useProjectAlertsFiredChart } from '@/lib/react-query/hooks'
import type { AlertsFiredPoint } from '@/lib/usage/alerts-usage'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import { USAGE_CHART_RESPONSIVE_CONTAINER_PROPS } from '@/lib/usage/chart-layout'
import {
  createCompactCountAxisTickFormatter,
  formatCompactCount,
} from '@/lib/usage/format-metric'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { resolveUsageDateBounds } from '@/lib/usage/usage-date-range'
import { cn } from '@/lib/utils'
import { SEVERITIES } from '../RuleFields'

const RADIUS = 2
/** Keeps the bars of a short range from turning into blocks. */
const MAX_BAR = 48
/** Space between stacked levels, so each reads on its own. */
const SEGMENT_GAP = 1

/** Most urgent first, as the legend and tooltip read; the bars stack the other way, critical on top. */
const LEVELS = [...SEVERITIES].reverse()

/** The last seven calendar days, today included, one bar each. */
function lastWeek(): DateRange {
  const now = new Date()
  return { from: startOfDay(subDays(now, 6)), to: now }
}

/** A bar per hour up to two days, a bar per day beyond, so each bar stays wide enough to read. */
function intervalFor(dateRange: DateRange | undefined): UsageChartInterval {
  const { from, to } = resolveUsageDateBounds(dateRange)
  return to.getTime() - from.getTime() <= 2 * 24 * 3_600_000 ? '1h' : '1d'
}

/** How many alerts the project's monitors fired over the last week, day by day and by level. */
export function AlertsFiredChart({ projectId }: { projectId: string }) {
  const t = useT()
  const [dateRange, setDateRange] = useState<DateRange | undefined>(lastWeek)
  const [zoomed, setZoomed] = useState(false)
  const interval = intervalFor(dateRange)
  const query = useProjectAlertsFiredChart(projectId, dateRange, interval)
  const points = useMemo(
    () => (query.isError ? [] : (query.data?.chartPoints ?? [])),
    [query.isError, query.data],
  )
  const { isLoading, isRefreshing } = getUsageChartLoadingProps(query, points)
  const total = query.data?.total ?? 0
  const changePercent = query.data?.changePercent ?? 0
  const levelTotals = useMemo(() => {
    const totals: Record<MonitorSeverity, number> = {
      info: 0,
      warning: 0,
      error: 0,
      critical: 0,
    }
    for (const point of points) {
      for (const level of SEVERITIES) totals[level.value] += point[level.value]
    }
    return totals
  }, [points])
  const max = useMemo(
    () => points.reduce((top, point) => Math.max(top, point.total), 0),
    [points],
  )
  const yTickFormatter = useMemo(
    () => createCompactCountAxisTickFormatter(max),
    [max],
  )
  const {
    canSelect,
    isSelecting,
    brushLeft,
    brushRight,
    surfaceClassName,
    chartProps,
  } = useUsageChartBrushSelect({
    points,
    chartInterval: interval,
    onDateRangeChange: (range) => {
      setDateRange(range)
      setZoomed(true)
    },
  })

  return (
    <UsageMetricCardShell>
      <div className="flex shrink-0 flex-col gap-3 border-b border-border px-4 py-4 sm:flex-row sm:items-end sm:justify-between">
        <div className="min-w-0">
          <h3 className="text-[14px] font-medium text-foreground">
            {t('Alerts fired')}
          </h3>
          <div className="mt-2 flex min-h-[52px] flex-wrap items-baseline gap-x-2 gap-y-1">
            {isLoading ? (
              <>
                <Skeleton className="h-7 w-28 shrink-0 rounded-sm" />
                <Skeleton className="h-4 w-44 max-w-full shrink-0 rounded-sm" />
              </>
            ) : (
              <UsageChartRefreshingOverlay
                isRefreshing={isRefreshing}
                className="flex flex-wrap items-baseline gap-x-2 gap-y-1"
              >
                <span className="text-[24px] font-semibold tabular-nums text-foreground">
                  {formatCompactCount(total, { compact: true })}
                </span>
                <span className="text-[13px] text-muted-foreground">
                  {t('alerts')}
                </span>
                {!query.isError && (
                  <span
                    className={cn(
                      'text-[12px] font-medium tabular-nums',
                      // More alerts is the bad direction.
                      changePercent > 0 && 'text-amber-600 dark:text-amber-400',
                      changePercent < 0 &&
                        'text-emerald-600 dark:text-emerald-400',
                      changePercent === 0 && 'text-muted-foreground',
                    )}
                  >
                    {changePercent > 0 ? '+' : ''}
                    {localizeDigits(String(changePercent))}% {t('vs previous period')}
                  </span>
                )}
              </UsageChartRefreshingOverlay>
            )}
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          {zoomed && (
            <Button
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 px-2 text-[12px] text-muted-foreground hover:text-foreground"
              onClick={() => {
                setDateRange(lastWeek())
                setZoomed(false)
              }}
            >
              <ZoomOut className="h-3.5 w-3.5" />
              {t('Reset zoom')}
            </Button>
          )}
          {!isLoading && !query.isError && (
            <ul className="flex flex-wrap items-center gap-x-4 gap-y-1">
              {LEVELS.map((level) => (
                <li
                  key={level.value}
                  className="flex items-center gap-1.5 text-[12px] text-muted-foreground"
                >
                  <ChartSeriesDot color={level.color} />
                  {t(level.label)}
                  <span className="tabular-nums text-foreground">
                    {levelTotals[level.value].toLocaleString(getIntlLocale())}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>

      <div className="flex flex-1 flex-col p-4">
        <div
          className={cn(
            'relative w-full shrink-0 text-muted-foreground',
            FORCE_LTR_CLASS,
          )}
          style={{ height: OVERVIEW_CHART_HEIGHT }}
        >
          {query.isError ? (
            <div className={overviewChartPanelErrorClass}>
              <AlertCircle className="h-8 w-8 shrink-0 text-muted-foreground" />
              <div className="max-w-sm">
                <p className="text-[13px] font-medium text-foreground">
                  {t("Couldn't load alerts usage")}
                </p>
                <p className="mt-1 text-[12px] leading-relaxed text-muted-foreground">
                  {t(
                    "We couldn't fetch usage data from the server. Check your connection and try again.",
                  )}
                </p>
              </div>
              <Button
                variant="outline"
                size="sm"
                onClick={() => void query.refetch()}
              >
                {t('Try again')}
              </Button>
            </div>
          ) : isLoading ? (
            <Skeleton
              role="status"
              aria-label={t('Loading usage data')}
              className="absolute inset-0 rounded-lg"
            />
          ) : (
            <UsageChartRefreshingOverlay isRefreshing={isRefreshing}>
              <div
                // A new window starts a fresh chart, so no tooltip points at an old bar.
                key={`${points[0]?.date ?? ''}-${points.length}`}
                className={cn('h-full w-full', surfaceClassName)}
                aria-label={
                  canSelect
                    ? t('Drag on the chart to select a date range')
                    : undefined
                }
              >
                <ResponsiveContainer
                  {...USAGE_CHART_RESPONSIVE_CONTAINER_PROPS}
                >
                  <BarChart
                    data={points}
                    margin={{ top: 8, right: 0, left: 0, bottom: 0 }}
                    barCategoryGap="20%"
                    {...chartProps}
                  >
                    <CartesianGrid
                      strokeDasharray="3 3"
                      stroke="var(--border)"
                      vertical={false}
                    />
                    <UsageChartXAxis
                      points={points}
                      dateRange={dateRange}
                      chartInterval={interval}
                    />
                    <UsageChartYAxis
                      tickFormatter={yTickFormatter}
                      allowDecimals={false}
                      // Keep a scale on a quiet week.
                      domain={max > 0 ? [0, 'auto'] : [0, 4]}
                    />
                    <Tooltip
                      isAnimationActive={false}
                      cursor={
                        isSelecting
                          ? false
                          : { fill: 'var(--muted)', opacity: 0.5 }
                      }
                      content={({ active, payload }) => {
                        const point = payload?.[0]?.payload as
                          | AlertsFiredPoint
                          | undefined
                        if (isSelecting || !active || !point) return null
                        return (
                          <AlertsTooltip point={point} interval={interval} />
                        )
                      }}
                    />
                    {SEVERITIES.map((level) => (
                      <Bar
                        key={level.value}
                        dataKey={level.value}
                        name={t(level.label)}
                        stackId="alerts"
                        fill={level.color}
                        maxBarSize={MAX_BAR}
                        isAnimationActive={false}
                        shape={segment(level.value)}
                      />
                    ))}
                    <UsageChartBrushReferenceArea
                      left={brushLeft}
                      right={brushRight}
                    />
                    {max === 0 && (
                      <PlotMessage>
                        {t('No alerts fired in this period')}
                      </PlotMessage>
                    )}
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </UsageChartRefreshingOverlay>
          )}
        </div>
      </div>

      <UsageMetricCardFooter description="Alerts your monitors opened during the selected period. Each time a monitor starts firing counts as one alert." />
    </UsageMetricCardShell>
  )
}

type SegmentProps = {
  x?: number
  y?: number
  width?: number
  height?: number
  fill?: string
  payload?: AlertsFiredPoint
}

/** The level stacked highest in a bar, which carries its rounded top. */
function topLevel(point: AlertsFiredPoint): MonitorSeverity | undefined {
  return LEVELS.find((level) => point[level.value] > 0)?.value
}

/**
 * One level's part of an hour's bar: the top one is rounded, the others leave
 * a hairline above them for the level stacked on top.
 */
function segment(level: MonitorSeverity) {
  // Recharts hands a shape its own props, typed loosely.
  return function Segment(props: unknown) {
    const {
      x = 0,
      y = 0,
      width = 0,
      height = 0,
      fill,
      payload,
    } = props as SegmentProps
    if (height <= 0 || width <= 0) return <g />
    const isTop = !!payload && topLevel(payload) === level
    const gap = isTop ? 0 : Math.min(SEGMENT_GAP, height - 1)
    const top = y + gap
    const h = height - gap
    if (h <= 0) return <g />
    if (!isTop) {
      return <rect x={x} y={top} width={width} height={h} fill={fill} />
    }
    const r = Math.min(RADIUS, width / 2, h)
    return (
      <path
        d={`M${x},${top + h} V${top + r} Q${x},${top} ${x + r},${top} H${x + width - r} Q${x + width},${top} ${x + width},${top + r} V${top + h} Z`}
        fill={fill}
      />
    )
  }
}

/** The bar's day or hour and its alerts by level, most urgent first. */
function AlertsTooltip({
  point,
  interval,
}: {
  point: AlertsFiredPoint
  interval: UsageChartInterval
}) {
  const t = useT()
  return (
    <div className="min-w-[160px] rounded-md border border-border bg-popover px-3 py-2 text-[12px]">
      <p className="mb-1.5 text-[11px] text-muted-foreground">
        {formatLocalizedDate(
          point.day,
          interval === '1d' ? 'EEE, MMM d, yyyy' : 'MMM d, yyyy HH:mm',
        )}
      </p>
      {LEVELS.map((level) => (
        <div
          key={level.value}
          className="flex items-center justify-between gap-6"
        >
          <span className="flex items-center gap-1.5 text-muted-foreground">
            <ChartSeriesDot color={level.color} />
            {t(level.label)}
          </span>
          <span className="tabular-nums text-foreground">
            {point[level.value].toLocaleString(getIntlLocale())}
          </span>
        </div>
      ))}
      <div className="mt-1 flex justify-between gap-6 border-t border-border pt-1">
        <span className="text-muted-foreground">{t('Total')}</span>
        <span className="font-medium tabular-nums text-foreground">
          {point.total.toLocaleString(getIntlLocale())}
        </span>
      </div>
    </div>
  )
}

/**
 * A note centered on the plot itself, clear of the axes' labels, as the chart
 * box's own center sits low and to one side.
 */
function PlotMessage({ children }: { children: string }) {
  const plot = usePlotArea()
  if (!plot) return null
  return (
    <text
      x={plot.x + plot.width / 2}
      y={plot.y + plot.height / 2}
      textAnchor="middle"
      dominantBaseline="central"
      fill="var(--muted-foreground)"
      fontSize={12}
      pointerEvents="none"
    >
      {children}
    </text>
  )
}
