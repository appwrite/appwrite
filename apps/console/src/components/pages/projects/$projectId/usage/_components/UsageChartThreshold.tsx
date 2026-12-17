'use client'

import { useEffect, useMemo, useRef, useState } from 'react'
import { Link, useParams } from '@tanstack/react-router'
import { ReferenceArea, ReferenceLine, usePlotArea } from 'recharts'
import { Gauge, GripHorizontal, Plus } from 'lucide-react'
import type {
  AlertComparator,
  AlertMetric,
  AlertResourceType,
  ParsedMonitor,
} from '@/lib/appwrite/monitors'
import {
  COMPARATORS,
  MB_SECONDS_PER_GB_HOUR,
  formatMetricValue,
  fromBytes,
  metricDefinition,
  type AlertUnit,
} from '@/lib/alerts/metrics'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import { USAGE_CHART_MARGIN } from '@/lib/usage/chart-layout'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import type { RuleForm } from '../../monitors/RuleFields'
import { useMonitorShortcuts } from '../../monitors/_components/MonitorShortcuts'
import { useConsoleProfile } from '@/hooks/use-console-profile'

/** The monitor threshold color, as the Create monitor chart draws it. */
const BREACH_COLOR = '#ef4444'
/** A paused monitor's line stays, without the alarm color. */
const PAUSED_COLOR = 'var(--muted-foreground)'

/** Space right of the plot that holds the handles, clear of the brush and tooltip. */
const GUTTER = 24
const HANDLE_SIZE = 18
/** A preview or a monitor that is not highlighted draws a dashed line. */
const DASH = '4 4'
const DASH_PERIOD = 8

/** A counter monitor sums its window, so one chart bucket is one window. */
const WINDOW_BY_INTERVAL: Record<UsageChartInterval, number> = {
  '1m': 60,
  '15m': 900,
  '1h': 3600,
  '1d': 86400,
}

/** How the draft names a counter's window, after its threshold. */
const PER_INTERVAL: Record<UsageChartInterval, string> = {
  '1m': 'per minute',
  '15m': 'per 15 minutes',
  '1h': 'per hour',
  '1d': 'per day',
}

/** What a chart's monitor watches: the whole project, or one of its resources. */
export type MonitorResource = { type: AlertResourceType; id: string }

const PROJECT: MonitorResource = { type: 'project', id: '' }
const NONE: readonly AlertMetric[] = []

type Scale = { top: number; ticks: number[] }
type Plot = { x: number; y: number; width: number; height: number }

/** A monitor already watching what the chart shows, with its threshold in chart units. */
type Standing = {
  id: string
  metric: AlertMetric
  name: string
  comparator: AlertComparator
  value: number
  paused: boolean
}

/** Zero to a round top in at most four steps of 1, 2, 2.5 or 5 times a power of ten. */
function axisScale(max: number, whole: boolean): Scale {
  if (!(max > 0)) return { top: 1, ticks: [0, 1] }
  const raw = max / 4
  const magnitude = 10 ** Math.floor(Math.log10(raw))
  const factors = whole && magnitude < 10 ? [1, 2, 5, 10] : [1, 2, 2.5, 5, 10]
  const factor = factors.find((entry) => entry * magnitude >= raw) ?? 10
  const step = whole ? Math.max(1, factor * magnitude) : factor * magnitude
  const count = Math.max(1, Math.ceil(max / step - 1e-9))
  const ticks = Array.from({ length: count + 1 }, (_, index) =>
    parseFloat((index * step).toPrecision(12)),
  )
  return { top: ticks[count], ticks }
}

/** Two significant digits, so a dragged threshold reads as a round number. */
function roundThreshold(value: number, unit: AlertUnit): number {
  if (!(value > 0)) return 0
  const step = 10 ** (Math.floor(Math.log10(value)) - 1)
  const rounded = parseFloat((Math.round(value / step) * step).toPrecision(12))
  if (unit === 'count') return Math.round(rounded)
  if (unit === 'percent') return Math.min(100, rounded)
  return rounded
}

/** Just over the highest value charted, rounded up to two significant digits. */
function defaultThreshold(peak: number, unit: AlertUnit): number {
  if (!(peak > 0)) return unit === 'bytes' ? 1e6 : 1
  const target = peak * 1.05
  const step = 10 ** (Math.floor(Math.log10(target)) - 1)
  const value = parseFloat((Math.ceil(target / step) * step).toPrecision(12))
  if (unit === 'count') return Math.ceil(value)
  if (unit === 'percent') return Math.min(100, value)
  return value
}

/** A chart value in the metric's unit, as monitors store and format it. */
function metricValue(value: number, unit: AlertUnit): number {
  return unit === 'gbHours' ? value * MB_SECONDS_PER_GB_HOUR : value
}

/**
 * Usage monitors on the chart's metric and resource. A counter monitor sums
 * its window, so it only matches a chart whose bucket is that window; a gauge
 * compares its latest value and matches at any interval.
 */
function standingMonitors(
  monitors: readonly ParsedMonitor[] | undefined,
  metric: AlertMetric | undefined,
  resource: MonitorResource,
  bucket: number,
): Standing[] {
  if (!metric || !monitors) return []
  const { counter, unit } = metricDefinition(metric)
  return monitors
    .filter(
      (monitor) =>
        monitor.type === 'usage' &&
        monitor.metric === metric &&
        monitor.resourceType === resource.type &&
        (resource.type === 'project' || monitor.resourceId === resource.id) &&
        (!counter || monitor.window === bucket),
    )
    .map((monitor) => ({
      id: monitor.$id,
      metric,
      name: monitor.name,
      comparator: monitor.comparator,
      value:
        unit === 'gbHours'
          ? monitor.threshold / MB_SECONDS_PER_GB_HOUR
          : monitor.threshold,
      paused: !monitor.enabled,
    }))
}

/**
 * A monitor threshold on a usage chart. Charts plot the metric in its form
 * unit (bytes, GB-hours or a count), so a chart value fills the form as is.
 *
 * Monitors already watching the chart's metric draw their lines all the time.
 * Where the page can create monitors, hovering the chart previews a new line
 * with a `+`. The `+` starts a draft: its line can be dragged, and the draft's
 * card creates the monitor or drops the draft.
 */
export function useUsageChartThreshold({
  metric: charted,
  alternatives = NONE,
  resource = PROJECT,
  points,
  chartInterval,
  margin = USAGE_CHART_MARGIN,
  reach = 0,
}: {
  metric: AlertMetric | undefined
  /**
   * Other series the chart draws on the same axis: their monitors show too,
   * and the draft can watch one of them instead.
   */
  alternatives?: readonly AlertMetric[]
  /** What a new monitor watches; the whole project when not given. */
  resource?: MonitorResource
  points: readonly { value: number }[]
  chartInterval: UsageChartInterval
  /** The chart's own margin, which gets room for the handles. */
  margin?: { top: number; right: number; bottom: number; left: number }
  /** A level the axis always reaches, such as a quota line the chart draws. */
  reach?: number
}) {
  // Where a chart shows what no monitor could watch, it draws none.
  const shortcuts = useMonitorShortcuts()
  const chartMonitors = shortcuts?.charts ? shortcuts : null
  const { isCloud } = useConsoleProfile()
  const onCreateMonitor = chartMonitors?.onCreateMonitor
  const { type: resourceType, id: resourceId } = resource
  // A metric not recorded for the resource, or not on this edition, has no
  // monitor to draw or create.
  const optionsKey = [charted, ...alternatives]
    .filter(
      (option): option is AlertMetric =>
        !!option &&
        metricDefinition(option).resourceTypes.includes(resourceType) &&
        (isCloud || !metricDefinition(option).cloud),
    )
    .join(' ')
  const options = useMemo(
    () => (optionsKey ? (optionsKey.split(' ') as AlertMetric[]) : []),
    [optionsKey],
  )
  const [choice, setChoice] = useState<AlertMetric | null>(null)
  const metric: AlertMetric | undefined =
    choice && options.includes(choice) ? choice : options[0]
  const bucket = WINDOW_BY_INTERVAL[chartInterval]
  const standing = useMemo(
    () =>
      options.flatMap((option) =>
        standingMonitors(
          chartMonitors?.monitors,
          option,
          { type: resourceType, id: resourceId },
          bucket,
        ),
      ),
    [chartMonitors?.monitors, options, resourceType, resourceId, bucket],
  )
  const canCreate = Boolean(metric && onCreateMonitor)
  const enabled = Boolean(
    metric && points.length > 0 && (canCreate || standing.length > 0),
  )
  const unit: AlertUnit = metric ? metricDefinition(metric).unit : 'count'
  const whole = unit === 'count'
  const peak = useMemo(
    () => points.reduce((max, point) => Math.max(max, point.value), 0),
    [points],
  )
  const [picked, setPicked] = useState<number | null>(null)
  // The axis holds still while the handle is dragged, so the line follows the pointer.
  const [frozen, setFrozen] = useState<Scale | null>(null)
  const [plot, setPlot] = useState<Plot | null>(null)
  const [hovered, setHovered] = useState(false)
  const [active, setActive] = useState(false)
  const [draft, setDraft] = useState(false)
  const [highlighted, setHighlighted] = useState<string | null>(null)

  // Before it is moved, the new line sits within the axis the data and the
  // standing monitors already need, so hovering never rescales the chart.
  const fallback = defaultThreshold(peak, unit)
  const standingMax = standing.reduce(
    (max, monitor) => Math.max(max, monitor.value),
    0,
  )
  const base = useMemo(
    () =>
      axisScale(
        Math.max(peak, standingMax, reach, peak > 0 ? 0 : fallback),
        whole,
      ),
    [peak, standingMax, reach, fallback, whole],
  )
  const value = picked ?? Math.min(fallback, base.top)
  const scale = useMemo(
    () =>
      frozen ??
      (picked === null
        ? base
        : axisScale(Math.max(peak, standingMax, reach, picked), whole)),
    [frozen, picked, base, peak, standingMax, reach, whole],
  )
  const editing = canCreate && draft
  const previewing = canCreate && !draft && (hovered || active)

  return {
    enabled,
    canCreate,
    metric,
    /** The metrics a new monitor can watch; more than one lets the draft choose. */
    options,
    setChoice,
    resource,
    unit,
    /** Seconds a new counter monitor sums: one chart bucket. */
    window: bucket,
    /** Words for that window after a counter's threshold; none for gauges. */
    per:
      metric && metricDefinition(metric).counter
        ? PER_INTERVAL[chartInterval]
        : null,
    value,
    scale,
    frozen,
    plot,
    standing,
    highlighted,
    /** The handle is pointed at or focused. */
    active,
    /** A new line is being placed: drag its handle, then create or cancel. */
    editing,
    /** The chart is hovered: a faint new line and its `+` show. */
    previewing,
    onCreateMonitor,
    setPicked,
    setFrozen,
    setPlot,
    setHovered,
    setActive,
    setDraft,
    setHighlighted,
    /** Chart margin, with room for the handles when a threshold can show. */
    margin: enabled ? { ...margin, right: GUTTER } : margin,
    /** Y-axis domain and ticks that keep every threshold in view. */
    yAxis: enabled
      ? { domain: [0, scale.top] as [number, number], ticks: scale.ticks }
      : undefined,
    /** The axis top, for tick labels; undefined when the chart picks its own. */
    axisMax: enabled ? scale.top : undefined,
  }
}

export type UsageChartThreshold = ReturnType<typeof useUsageChartThreshold>

/**
 * Threshold lines inside the chart, under its tooltip: each standing monitor's,
 * and the new one while it shows, with a wash over the values that would fire
 * while it is drafted. Reports the plot area so the handles line up.
 */
export function UsageChartThresholdLine({
  threshold,
}: {
  threshold: UsageChartThreshold
}) {
  const area = usePlotArea()
  const { setPlot } = threshold
  const x = area?.x
  const y = area?.y
  const width = area?.width
  const height = area?.height

  useEffect(() => {
    if (
      x === undefined ||
      y === undefined ||
      width === undefined ||
      height === undefined
    ) {
      return
    }
    setPlot((current) =>
      current &&
      current.x === x &&
      current.y === y &&
      current.width === width &&
      current.height === height
        ? current
        : { x, y, width, height },
    )
  }, [x, y, width, height, setPlot])

  const { value, scale, frozen, editing, previewing, standing, highlighted } =
    threshold
  // A value dragged past the top waits there until the axis grows on release.
  const shown = Math.min(value, scale.top)

  return (
    <>
      {standing.map((monitor) => (
        <ReferenceLine
          key={monitor.id}
          y={Math.min(monitor.value, scale.top)}
          stroke={monitor.paused ? PAUSED_COLOR : BREACH_COLOR}
          strokeDasharray={highlighted === monitor.id ? undefined : DASH}
          strokeOpacity={highlighted === monitor.id ? 1 : 0.7}
        />
      ))}
      {editing && (
        <ReferenceArea
          y1={shown}
          y2={scale.top}
          fill={BREACH_COLOR}
          fillOpacity={0.05}
          ifOverflow="hidden"
        />
      )}
      {(editing || previewing) && (
        <ReferenceLine
          y={shown}
          stroke={BREACH_COLOR}
          strokeDasharray={editing ? undefined : DASH}
          strokeOpacity={editing ? 1 : 0.6}
          strokeWidth={lineWidth(frozen)}
        />
      )}
    </>
  )
}

/** `Latency alert: > 1,300 requests` */
function standingLabel(
  monitor: Standing,
  metric: AlertMetric,
  unit: AlertUnit,
) {
  const symbol =
    COMPARATORS.find((entry) => entry.value === monitor.comparator)?.symbol ??
    monitor.comparator
  return `${monitor.name}: ${symbol} ${formatMetricValue(metric, metricValue(monitor.value, unit))}`
}

/**
 * The handles right of the plot. Each standing monitor has a marker that opens
 * it. Hovering the chart shows a `+`; pressing it starts a draft and turns it
 * into a grip that drags the line. Only the draft card's Create monitor opens
 * the form; Cancel or Escape drops the draft. Arrow keys move the grip.
 */
export function UsageChartThresholdHandle({
  threshold,
}: {
  threshold: UsageChartThreshold
}) {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const containerRef = useRef<HTMLDivElement>(null)
  const drag = useRef<{ startY: number; moved: boolean } | null>(null)
  // Where the chart's right-click menu opened, and the level under it.
  const [menu, setMenu] = useState<{
    x: number
    y: number
    level: number
  } | null>(null)
  const openMenu = useRef<(event: MouseEvent) => void>(() => {})
  const {
    enabled,
    metric,
    options,
    setChoice,
    unit,
    per,
    value,
    scale,
    frozen,
    plot,
    standing,
    active,
    editing,
    previewing,
    onCreateMonitor,
    setPicked,
    setFrozen,
    setHovered,
    setActive,
    setDraft,
    setHighlighted,
  } = threshold

  // Hovering anywhere on the chart, the plot or the handles, previews the new line.
  useEffect(() => {
    const chart = containerRef.current?.parentElement
    if (!chart) return
    const enter = () => setHovered(true)
    const leave = () => setHovered(false)
    const context = (event: MouseEvent) => openMenu.current(event)
    chart.addEventListener('pointerenter', enter)
    chart.addEventListener('pointerleave', leave)
    chart.addEventListener('contextmenu', context)
    return () => {
      chart.removeEventListener('pointerenter', enter)
      chart.removeEventListener('pointerleave', leave)
      chart.removeEventListener('contextmenu', context)
    }
  }, [enabled, setHovered])

  // A right-click on the plot offers a monitor at the level under the cursor;
  // elsewhere, or where the chart can't create one, the browser's menu shows.
  openMenu.current = (event) => {
    const bounds = containerRef.current?.getBoundingClientRect()
    if (!enabled || !metric || !onCreateMonitor || !plot || !bounds) return
    const y = event.clientY - bounds.top
    if (y < plot.y || y > plot.y + plot.height) return
    event.preventDefault()
    const ratio = 1 - (y - plot.y) / plot.height
    const level = roundThreshold(Math.max(0, ratio) * scale.top, unit)
    const place = () => setMenu({ x: event.clientX - bounds.left, y, level })
    // Opens once the right button is up, so its release can't pick an item.
    if (event.buttons & 2) {
      window.addEventListener('pointerup', place, { once: true })
    } else {
      place()
    }
  }

  if (!enabled || !metric) return null

  const yOf = (level: number) =>
    plot
      ? plot.y + plot.height * (1 - Math.min(1, Math.max(0, level / scale.top)))
      : 0
  const handleX = plot ? plot.x + plot.width + GUTTER / 2 : 0
  const lineY = yOf(value)
  const label = formatMetricValue(metric, metricValue(value, unit))
  const [before, after] = t('Alert above {value}').split('{value}')
  const shown = editing || previewing

  const valueAt = (clientY: number, held: Scale) => {
    const bounds = containerRef.current?.getBoundingClientRect()
    if (!bounds || !plot) return value
    const ratio = 1 - (clientY - bounds.top - plot.y) / plot.height
    return roundThreshold(Math.max(0, ratio) * held.top, unit)
  }

  const nudge = (direction: 1 | -1) => {
    const step =
      value > 0 ? 10 ** (Math.floor(Math.log10(value)) - 1) : scale.top / 40
    const next = Math.max(
      0,
      value + direction * (unit === 'count' ? Math.max(1, step) : step),
    )
    setPicked(roundThreshold(next, unit))
  }

  const cancel = () => {
    setDraft(false)
    setPicked(null)
    setFrozen(null)
  }

  const create = (level = value, watched: AlertMetric = metric) => {
    if (!onCreateMonitor) return
    const fields: Partial<RuleForm> = {
      metric: watched,
      resourceType: threshold.resource.type,
      resourceId: threshold.resource.id,
      comparator: 'greaterThan',
      window: threshold.window,
      threshold: level,
    }
    if (unit === 'bytes') {
      const { amount, unit: byteUnit } = fromBytes(Math.round(level))
      fields.threshold = amount
      fields.byteUnit = byteUnit
    }
    onCreateMonitor(fields)
    cancel()
  }

  // The menu's draft starts at the clicked level, ready to drag or create.
  const draftAt = (level: number) => {
    setFrozen(null)
    setPicked(level)
    setDraft(true)
  }

  // The card sits over the line near the plot's right edge, under it near the top.
  const cardAbove = plot ? lineY - plot.y > 56 : true

  return (
    <div
      ref={containerRef}
      className="pointer-events-none absolute inset-0 z-[5]"
    >
      {plot &&
        projectId &&
        standing.map((monitor) => (
          <StandingMarker
            key={monitor.id}
            projectId={projectId}
            monitor={monitor}
            label={standingLabel(monitor, monitor.metric, unit)}
            plot={plot}
            y={yOf(monitor.value)}
            onHighlight={setHighlighted}
          />
        ))}
      {plot && onCreateMonitor && (
        <>
          {/* The new line carries on from the plot edge to its handle. */}
          {shown && (
            <Connector
              plot={plot}
              y={lineY}
              color={BREACH_COLOR}
              width={lineWidth(frozen)}
              dashed={!editing}
              opacity={editing ? 1 : 0.6}
            />
          )}
          <ThresholdLabel
            text={t('Add monitor threshold')}
            plot={plot}
            y={lineY}
            visible={previewing && active}
          />
          <div
            role={editing ? 'slider' : 'button'}
            tabIndex={0}
            aria-label={editing ? t('Threshold') : t('Add monitor threshold')}
            aria-valuemin={editing ? 0 : undefined}
            aria-valuemax={editing ? scale.top : undefined}
            aria-valuenow={editing ? value : undefined}
            aria-valuetext={editing ? label : undefined}
            className={cn(
              'absolute flex touch-none items-center justify-center rounded-full border shadow-sm outline-none transition-[opacity,background-color,color] duration-150 focus-visible:ring-2 focus-visible:ring-red-500/40',
              shown
                ? 'pointer-events-auto opacity-100'
                : 'pointer-events-none opacity-0',
              editing
                ? 'cursor-ns-resize bg-red-500 text-white'
                : 'cursor-ns-resize bg-background text-red-500 hover:bg-red-500 hover:text-white',
            )}
            style={{
              left: handleX - HANDLE_SIZE / 2,
              top: lineY - HANDLE_SIZE / 2,
              width: HANDLE_SIZE,
              height: HANDLE_SIZE,
              borderColor: BREACH_COLOR,
            }}
            onPointerEnter={() => setActive(true)}
            onPointerLeave={() => setActive(false)}
            // Tabbing to the hidden `+` shows it.
            onFocus={() => setActive(true)}
            onBlur={() => setActive(false)}
            onPointerDown={(event) => {
              if (event.button !== 0) return
              event.preventDefault()
              event.currentTarget.focus()
              event.currentTarget.setPointerCapture(event.pointerId)
              drag.current = { startY: event.clientY, moved: false }
              // Pressing the `+` starts the draft; holding on drags it at once.
              setDraft(true)
              setFrozen(scale)
            }}
            onPointerMove={(event) => {
              const current = drag.current
              if (!current) return
              if (
                !current.moved &&
                Math.abs(event.clientY - current.startY) < 3
              ) {
                return
              }
              current.moved = true
              setPicked(valueAt(event.clientY, frozen ?? scale))
            }}
            onPointerUp={(event) => {
              if (event.currentTarget.hasPointerCapture(event.pointerId)) {
                event.currentTarget.releasePointerCapture(event.pointerId)
              }
              drag.current = null
              setFrozen(null)
            }}
            onPointerCancel={() => {
              drag.current = null
              setFrozen(null)
            }}
            onKeyDown={(event) => {
              if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
                setDraft(true)
                nudge(event.key === 'ArrowUp' ? 1 : -1)
              } else if (
                !editing &&
                (event.key === 'Enter' || event.key === ' ')
              ) {
                setDraft(true)
              } else if (editing && event.key === 'Escape') {
                cancel()
              } else {
                return
              }
              event.preventDefault()
            }}
          >
            {editing ? (
              <GripHorizontal className="h-3 w-3" strokeWidth={2.5} />
            ) : (
              <Plus className="h-3 w-3" strokeWidth={2.5} />
            )}
          </div>
          {editing && (
            <div
              role="group"
              aria-label={t('New monitor')}
              className={cn(
                'pointer-events-auto absolute flex flex-wrap items-center justify-end gap-x-3 gap-y-1.5 rounded-lg border border-border bg-popover py-1.5 pe-1.5 ps-3 shadow-md',
                cardAbove && '-translate-y-full',
              )}
              style={{
                right: GUTTER + 4,
                top: cardAbove ? lineY - 8 : lineY + 8,
                maxWidth: Math.max(160, plot.width - 16),
              }}
              onKeyDown={(event) => {
                if (event.key !== 'Escape') return
                event.preventDefault()
                cancel()
              }}
            >
              {options.length > 1 ? (
                <div
                  role="radiogroup"
                  aria-label={t('Metric')}
                  className="flex rounded-md border border-border p-0.5"
                >
                  {options.map((option) => (
                    <button
                      key={option}
                      type="button"
                      role="radio"
                      aria-checked={option === metric}
                      className={cn(
                        'rounded px-1.5 py-0.5 text-[11px] outline-none focus-visible:ring-2 focus-visible:ring-ring',
                        option === metric
                          ? 'bg-muted font-medium text-foreground'
                          : 'text-muted-foreground hover:text-foreground',
                      )}
                      onClick={() => setChoice(option)}
                    >
                      {t(metricDefinition(option).label)}
                    </button>
                  ))}
                </div>
              ) : null}
              <p className="text-[12px] text-muted-foreground">
                {before}
                <span className="font-medium tabular-nums text-red-600 dark:text-red-400">
                  {label}
                </span>
                {after}
                {per ? ` ${t(per)}` : null}
              </p>
              <div className="flex items-center gap-1">
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 px-2 text-[12px]"
                  onClick={cancel}
                >
                  {t('Cancel')}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  className="h-7 px-2.5 text-[12px]"
                  aria-label={t('Create monitor above {value}').replace(
                    '{value}',
                    label,
                  )}
                  onClick={() => create()}
                >
                  {t('Create monitor')}
                </Button>
              </div>
            </div>
          )}
        </>
      )}
      {menu ? (
        <DropdownMenu
          open
          onOpenChange={(open) => {
            if (!open) setMenu(null)
          }}
        >
          <DropdownMenuTrigger asChild>
            <span
              aria-hidden
              className="absolute h-px w-px"
              style={{ left: menu.x, top: menu.y }}
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" sideOffset={2} className="w-72">
            <DropdownMenuLabel className="truncate text-[11px] font-normal text-muted-foreground">
              {t(metricDefinition(metric).label)}
            </DropdownMenuLabel>
            {options.map((option) => (
              <DropdownMenuItem
                key={option}
                onSelect={() =>
                  openDialogAfterOverlayCloses(() => create(menu.level, option))
                }
              >
                <MenuItemContent icon={Gauge}>
                  {options.length > 1
                    ? `${t(metricDefinition(option).label)} · `
                    : ''}
                  {t('Create monitor above {value}').replace(
                    '{value}',
                    formatMetricValue(option, metricValue(menu.level, unit)),
                  )}
                </MenuItemContent>
              </DropdownMenuItem>
            ))}
            <DropdownMenuItem onSelect={() => draftAt(menu.level)}>
              <MenuItemContent icon={Plus}>
                {t('Add threshold here')}
              </MenuItemContent>
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      ) : null}
    </div>
  )
}

/** A line's label at the plot's right end, above the line or under it near the top. */
function ThresholdLabel({
  text,
  plot,
  y,
  visible,
  paused = false,
}: {
  text: string
  plot: Plot
  y: number
  visible: boolean
  paused?: boolean
}) {
  const below = y - plot.y < 24
  return (
    <span
      aria-hidden
      className={cn(
        'absolute whitespace-nowrap rounded bg-background/90 px-1.5 py-0.5 text-[11px] font-medium tabular-nums transition-opacity duration-150',
        paused ? 'text-muted-foreground' : 'text-red-600 dark:text-red-400',
        visible ? 'opacity-100' : 'opacity-0',
        !below && '-translate-y-full',
      )}
      style={{ right: GUTTER + 2, top: below ? y + 4 : y - 4 }}
    >
      {text}
    </span>
  )
}

/** A standing monitor's end of line: a dot that opens the monitor. */
function StandingMarker({
  projectId,
  monitor,
  label,
  plot,
  y,
  onHighlight,
}: {
  projectId: string
  monitor: Standing
  label: string
  plot: Plot
  y: number
  onHighlight: (id: string | null) => void
}) {
  const [shown, setShown] = useState(false)
  const color = monitor.paused ? PAUSED_COLOR : BREACH_COLOR
  const show = (next: boolean) => {
    setShown(next)
    onHighlight(next ? monitor.id : null)
  }
  return (
    <>
      <Connector
        plot={plot}
        y={y}
        color={color}
        dashed={!shown}
        opacity={shown ? 1 : 0.7}
      />
      <ThresholdLabel
        text={label}
        plot={plot}
        y={y}
        visible={shown}
        paused={monitor.paused}
      />
      <Link
        to="/projects/$projectId/monitors/$monitorId"
        params={{ projectId, monitorId: monitor.id }}
        aria-label={label}
        className="pointer-events-auto absolute flex items-center justify-center rounded-full outline-none focus-visible:ring-2 focus-visible:ring-red-500/40"
        style={{
          left: plot.x + plot.width + GUTTER / 2 - HANDLE_SIZE / 2,
          top: y - HANDLE_SIZE / 2,
          width: HANDLE_SIZE,
          height: HANDLE_SIZE,
        }}
        onPointerEnter={() => show(true)}
        onPointerLeave={() => show(false)}
        onFocus={() => show(true)}
        onBlur={() => show(false)}
      >
        <span
          className="h-2 w-2 rounded-full ring-2 ring-background"
          style={{ backgroundColor: color }}
        />
      </Link>
    </>
  )
}

/** The new line thickens while its grip is held. */
function lineWidth(frozen: Scale | null): number {
  return frozen ? 1.5 : 1
}

/**
 * Carries a line on from the plot's right edge to its handle, stroked as the
 * chart strokes the line so the two read as one.
 */
function Connector({
  plot,
  y,
  color,
  width = 1,
  dashed,
  opacity,
}: {
  plot: Plot
  y: number
  color: string
  width?: number
  dashed: boolean
  opacity: number
}) {
  // A whole-pixel box, so the stroke centers on `y` as the chart's stroke does.
  const top = Math.floor(y) - 2
  return (
    <svg
      aria-hidden
      className="absolute overflow-visible"
      style={{ left: plot.x + plot.width, top, width: GUTTER / 2, height: 4 }}
    >
      <line
        x1={0}
        x2={GUTTER / 2}
        y1={y - top}
        y2={y - top}
        style={{ stroke: color }}
        strokeWidth={width}
        strokeOpacity={opacity}
        strokeDasharray={dashed ? DASH : undefined}
        // Picks the dashes up where the chart's line leaves them.
        strokeDashoffset={dashed ? plot.width % DASH_PERIOD : undefined}
      />
    </svg>
  )
}
