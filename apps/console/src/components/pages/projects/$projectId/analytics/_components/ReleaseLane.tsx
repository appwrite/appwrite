import { useMemo, useState } from 'react'
import { usePlotArea } from 'recharts'
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from '@/components/ui/popover'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { analyticsPropFilterAttribute } from '@/lib/analytics/analytics-filters'
import { USAGE_CHART_X_AXIS_PADDING } from '@/lib/usage/chart-layout'
import { ANALYTICS_APP_VERSION_PROP } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { useAnalyticsFilters } from './analytics-filters-context'
import { mergeNearbyBuckets, placeLabels } from './chart-series'

const VERSION_ATTRIBUTE = analyticsPropFilterAttribute(
  ANALYTICS_APP_VERSION_PROP,
)

/** Height of a version label; the row above the plot holds one. */
const LABEL_HEIGHT = 16
/** Between the label row and the top of the plot. */
const LABEL_OFFSET = 4
/** Chart margin above the plot that the label row needs. */
export const RELEASE_LANE_HEIGHT = LABEL_HEIGHT + LABEL_OFFSET + 2
/** Space a label keeps from its neighbours. */
const LABEL_GAP = 6
/** Padding inside a label's button, both sides together. */
const LABEL_PADDING = 8
/** Hit area of an unlabelled release's dot. */
const DOT_BOX = 12
/** Releases closer than this, in pixels, share one line. */
const MIN_LINE_GAP = DOT_BOX
const LABEL_FONT = '500 11px'

export type ChartRelease = {
  /** First seen, as an ISO instant. */
  date: string
  version: string
}

let measureContext: CanvasRenderingContext2D | null | undefined

/** Width of a label's text in the chart's font, estimated without a canvas. */
function textWidth(text: string): number {
  if (measureContext === undefined) {
    measureContext =
      typeof document === 'undefined'
        ? null
        : document.createElement('canvas').getContext('2d')
    if (measureContext) {
      measureContext.font = `${LABEL_FONT} ${getComputedStyle(document.body).fontFamily}`
    }
  }
  return Math.ceil(measureContext?.measureText(text).width ?? text.length * 6.5)
}

/**
 * Releases on the chart: an amber dashed line where each version was first
 * seen, and its name in a row above the plot. When names would collide, the
 * more important release keeps its label (the newest, then the most used) and
 * the others get a fainter line with a dot on top; releases too close to tell
 * apart share a line. Each label or dot lists its releases, a shortcut to the
 * version filter.
 *
 * A chart child: Recharts renders it in the SVG with the plot's geometry.
 */
export function ReleaseLane({
  groups,
  count,
  priority,
  days,
}: {
  /** Releases by bucket index, oldest first in each bucket. */
  groups: ReadonlyMap<number, readonly ChartRelease[]>
  /** Buckets on the x-axis. */
  count: number
  /** Higher keeps its label first. */
  priority: (release: ChartRelease) => number
  /** Each bucket's day, `yyyy-MM-dd`, for tests and tools. */
  days: readonly string[]
}) {
  const plot = usePlotArea()

  const lines = useMemo(() => {
    if (!plot || count === 0) return []
    // The x-axis is a point scale, inset by its padding.
    const left = plot.x + USAGE_CHART_X_AXIS_PADDING.left
    const span =
      plot.width -
      USAGE_CHART_X_AXIS_PADDING.left -
      USAGE_CHART_X_AXIS_PADDING.right
    const step = count > 1 ? span / (count - 1) : 0
    const xOf = (index: number) =>
      count > 1 ? left + index * step : plot.x + plot.width / 2
    const merged = mergeNearbyBuckets(
      groups,
      step > 0 ? Math.ceil(MIN_LINE_GAP / step) : 1,
    )
    const entries = [...merged].map(([index, releases]) => {
      const newest = releases[releases.length - 1]
      const text =
        releases.length > 1
          ? `${newest.version} +${releases.length - 1}`
          : newest.version
      return {
        index,
        releases,
        text,
        x: xOf(index),
        width: textWidth(text) + LABEL_PADDING,
        priority: Math.max(...releases.map(priority)),
      }
    })
    const starts = placeLabels(entries, plot.x, plot.x + plot.width, LABEL_GAP)
    return entries.map((entry, position) => ({
      ...entry,
      start: starts.get(position) ?? null,
    }))
  }, [plot, count, groups, priority])

  if (!plot || lines.length === 0) return null
  const rowTop = plot.y - LABEL_OFFSET - LABEL_HEIGHT

  return (
    <g className="release-lane">
      {lines.map((line) => (
        <line
          key={`line-${line.index}`}
          x1={line.x}
          x2={line.x}
          // A labelled line reaches its label, so a label moved sideways
          // still reads as this line's.
          y1={line.start === null ? plot.y : rowTop + LABEL_HEIGHT}
          y2={plot.y + plot.height}
          stroke="var(--color-amber-500)"
          strokeOpacity={line.start === null ? 0.3 : 0.75}
          strokeWidth={1}
          strokeDasharray="3 3"
          pointerEvents="none"
        />
      ))}
      {lines.map((line) => (
        <foreignObject
          key={`label-${line.index}`}
          x={line.start ?? line.x - DOT_BOX / 2}
          y={line.start === null ? plot.y - DOT_BOX / 2 : rowTop}
          width={line.start === null ? DOT_BOX : line.width}
          height={line.start === null ? DOT_BOX : LABEL_HEIGHT}
          className="overflow-visible"
        >
          <ReleaseButton
            releases={line.releases}
            labelled={line.start !== null}
            day={days[line.index]}
          />
        </foreignObject>
      ))}
    </g>
  )
}

/** A release's label, or its dot when unlabelled; opens the list of its releases. */
function ReleaseButton({
  releases,
  labelled,
  day,
}: {
  releases: readonly ChartRelease[]
  /** False draws a dot. */
  labelled: boolean
  day: string | undefined
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const { addEqualFilter } = useAnalyticsFilters()
  const newest = releases[releases.length - 1]
  const label =
    releases.length > 1
      ? t('{count} releases').replace('{count}', String(releases.length))
      : t('Release {version}').replace('{version}', newest.version)

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          aria-label={label}
          data-release-day={day}
          // The chart's drag-to-select and click-to-add listen on its wrapper.
          onMouseDown={(event) => event.stopPropagation()}
          onClick={(event) => event.stopPropagation()}
          className={cn(
            'flex size-full cursor-pointer items-center justify-center rounded-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
            labelled
              ? 'whitespace-nowrap text-[11px] font-medium leading-none tabular-nums text-amber-600 transition-colors hover:bg-amber-500/10 data-[state=open]:bg-amber-500/15 dark:text-amber-400'
              : 'group'
          )}
        >
          {labelled ? (
            <>
              {newest.version}
              {releases.length > 1 ? (
                <span className="ms-1 opacity-60">+{releases.length - 1}</span>
              ) : null}
            </>
          ) : (
            <span className="size-[5px] rounded-full bg-amber-500 opacity-70 transition-transform group-hover:scale-150 group-hover:opacity-100 group-data-[state=open]:scale-150 group-data-[state=open]:opacity-100" />
          )}
        </button>
      </PopoverTrigger>
      {/* Portaled, but React events still bubble to the chart's drag and click-to-add. */}
      <PopoverContent
        side="bottom"
        className="w-64 p-1"
        onMouseDown={(event) => event.stopPropagation()}
        onClick={(event) => event.stopPropagation()}
      >
        <p className="px-2 pb-1 pt-1.5 text-[11px] text-muted-foreground">
          {t('Releases')}
        </p>
        <ul className="max-h-64 overflow-y-auto">
          {[...releases].reverse().map((release) => (
            <li key={release.version}>
              <button
                type="button"
                title={t('Show only this version')}
                onClick={() => {
                  setOpen(false)
                  addEqualFilter(VERSION_ATTRIBUTE, release.version)
                }}
                className="flex w-full items-center justify-between gap-3 rounded-sm px-2 py-1.5 text-start text-[12px] transition-colors hover:bg-accent focus-visible:bg-accent focus-visible:outline-none"
              >
                <span className="flex min-w-0 items-center gap-2">
                  <span className="size-2 shrink-0 rounded-[2px] bg-amber-500" />
                  <span className="truncate font-mono text-foreground">
                    {release.version}
                  </span>
                </span>
                <span className="shrink-0 tabular-nums text-muted-foreground">
                  {formatLocalizedDate(new Date(release.date), 'MMM d, HH:mm')}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </PopoverContent>
    </Popover>
  )
}
