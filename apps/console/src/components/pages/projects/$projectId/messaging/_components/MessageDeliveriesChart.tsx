import { useMemo } from 'react'
import {
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  usePlotArea,
} from 'recharts'
import {
  SeriesChartXAxis,
  UsageChartYAxis,
} from '@/components/global/shared/ChartXAxis'
import { ChartSeriesDot } from '@/components/global/shared/ChartSeriesDot'
import { Skeleton } from '@/components/ui/skeleton'
import { formatLocalizedDate, getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import { createCompactCountAxisTickFormatter } from '@/lib/usage/format-metric'
import {
  MESSAGING_DELIVERED_COLOR,
  MESSAGING_FAILED_COLOR,
  type MessageDeliveryPoint,
} from '@/lib/usage/messaging-usage'
import { cn } from '@/lib/utils'

/**
 * Recipients a message reached and missed per time bucket, stacked, so the
 * shape of the send and where it went wrong read at a glance.
 */
export function MessageDeliveriesChart({
  points,
  interval,
  loading,
  emptyLabel,
  height = 200,
}: {
  points: readonly MessageDeliveryPoint[]
  interval: UsageChartInterval
  loading: boolean
  /** Centered on the plot when nothing was recorded in the window. */
  emptyLabel: string
  height?: number
}) {
  const t = useT()
  const data = useMemo(
    () =>
      points.map((point) => ({ ...point, total: point.sent + point.failed })),
    [points],
  )
  const spansDays =
    data.length > 1 &&
    data[data.length - 1].day.getTime() - data[0].day.getTime() >
      24 * 60 * 60_000
  const labels = useMemo(
    () =>
      data.map((point) =>
        formatLocalizedDate(
          point.day,
          interval === '1d' ? 'MMM d' : spansDays ? 'MMM d, HH:mm' : 'HH:mm',
        ),
      ),
    [data, interval, spansDays],
  )
  const max = useMemo(
    () => data.reduce((top, point) => Math.max(top, point.total), 0),
    [data],
  )
  const yTickFormatter = useMemo(
    () => createCompactCountAxisTickFormatter(max),
    [max],
  )

  if (loading && data.length === 0) {
    return <Skeleton className="w-full rounded-md" style={{ height }} />
  }

  return (
    <div
      // A new window starts a fresh chart, so no tooltip points at an old bar.
      key={`${data[0]?.date ?? ''}-${data.length}`}
      className={cn('relative w-full text-muted-foreground', FORCE_LTR_CLASS)}
      style={{ height }}
    >
      <ResponsiveContainer width="100%" height="100%">
        <BarChart
          data={data}
          margin={{ top: 4, right: 0, left: 0, bottom: 0 }}
          barCategoryGap="16%"
        >
          <CartesianGrid
            strokeDasharray="3 3"
            stroke="var(--border)"
            vertical={false}
          />
          <SeriesChartXAxis pointCount={data.length} labels={labels} />
          <UsageChartYAxis
            tickFormatter={yTickFormatter}
            allowDecimals={false}
            // Keep a scale on an empty window.
            domain={max > 0 ? [0, 'auto'] : [0, 4]}
          />
          <Tooltip
            cursor={{ fill: 'var(--muted)', opacity: 0.5 }}
            isAnimationActive={false}
            content={({ active, payload }) => {
              if (!active || !payload?.length) return null
              const point = payload[0].payload as MessageDeliveryPoint
              return (
                <div className="min-w-[160px] rounded-md border border-border bg-popover px-3 py-2 text-[12px]">
                  <p className="mb-1.5 text-[11px] text-muted-foreground">
                    {formatLocalizedDate(
                      point.day,
                      interval === '1d' ? 'MMM d, yyyy' : 'MMM d, HH:mm',
                    )}
                  </p>
                  <TooltipRow
                    color={MESSAGING_DELIVERED_COLOR}
                    label={t('Delivered')}
                    value={point.sent}
                  />
                  <TooltipRow
                    color={MESSAGING_FAILED_COLOR}
                    label={t('Failed')}
                    value={point.failed}
                  />
                </div>
              )
            }}
          />
          <Bar
            dataKey="sent"
            name={t('Delivered')}
            stackId="deliveries"
            fill={MESSAGING_DELIVERED_COLOR}
            isAnimationActive={false}
          />
          <Bar
            dataKey="failed"
            name={t('Failed')}
            stackId="deliveries"
            fill={MESSAGING_FAILED_COLOR}
            radius={[2, 2, 0, 0]}
            isAnimationActive={false}
          />
          {max === 0 && !loading && <PlotMessage>{emptyLabel}</PlotMessage>}
        </BarChart>
      </ResponsiveContainer>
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

function TooltipRow({
  color,
  label,
  value,
}: {
  color: string
  label: string
  value: number
}) {
  return (
    <div className="flex items-center justify-between gap-6">
      <span className="flex items-center gap-1.5 text-muted-foreground">
        <ChartSeriesDot color={color} />
        {label}
      </span>
      <span className="text-foreground tabular-nums">
        {value.toLocaleString(getIntlLocale())}
      </span>
    </div>
  )
}
