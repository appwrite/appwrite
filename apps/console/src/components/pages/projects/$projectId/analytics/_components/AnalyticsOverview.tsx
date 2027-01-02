import {
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from 'react'
import { useQueries } from '@tanstack/react-query'
import { format } from 'date-fns'
import { Link } from '@tanstack/react-router'
import type { DateRange } from 'react-day-picker'
import {
  Area,
  CartesianGrid,
  ComposedChart,
  Line,
  ReferenceLine,
  ResponsiveContainer,
  Tooltip,
} from 'recharts'
import { AnalyticsPropertyType, type Models } from '@appwrite.io/console'
import {
  BellRing,
  Info,
  MessageSquarePlus,
  MessageSquareText,
} from 'lucide-react'
import { toast } from 'sonner'
import { cn } from '@/lib/utils'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import { createCompactCountAxisTickFormatter } from '@/lib/usage/format-metric'
import { USAGE_CHART_RESPONSIVE_CONTAINER_PROPS } from '@/lib/usage/chart-layout'
import { CHART_ANIMATION_DISABLED } from '@/lib/usage/chart-animation'
import { USAGE_CHART_FADE_IN_CLASS_NAME } from '@/lib/usage/usage-chart-loading'
import { useUsageChartBrushSelect } from '@/hooks/use-usage-chart-brush'
import {
  UsageChartXAxis,
  UsageChartYAxis,
} from '@/components/global/shared/ChartXAxis'
import { ChartSeriesDot } from '@/components/global/shared/ChartSeriesDot'
import { AnimatedCounter } from '@/components/global/shared/AnimatedCounter'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { Button } from '@/components/ui/button'
import {
  Tooltip as UiTooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { UsageChartBrushReferenceArea } from '../../usage/_components/UsageChartBrushReferenceArea'
import {
  OVERVIEW_CHART_HEIGHT,
  overviewChartPanelBodyClass,
  overviewChartPanelChartAreaClass,
  overviewChartPanelChartFillClass,
  overviewChartPanelErrorClass,
} from '../../overview/chart-panel'
import {
  analyticsStatsQueryOptions,
  useAnalyticsAnnotationAuthors,
  useAnalyticsAnnotations,
  useAnalyticsEventMetrics,
  useDeleteAnalyticsAnnotation,
  useProject,
  useAnalyticsStats,
  type AnalyticsChartInterval,
  type AnalyticsCompareMode,
  type AnalyticsRange,
  type AnalyticsRelease,
} from '@/lib/react-query/hooks'
import { compareModeLabel, formatAnalyticsRangeLabel } from './CompareControl'
import { MetricInfo, type AnalyticsMetricInfoKey } from './MetricInfo'
import { useAnalyticsFilters } from './analytics-filters-context'
import { AnalyticsFilterChips } from './AnalyticsFilterChips'
import { ChangeBadge } from './ChangeBadge'
import {
  ANNOTATION_LANE_HEIGHT,
  ANNOTATION_LINE_PROPS,
  AnnotationCursor,
  AnnotationMarker,
} from './AnnotationMarker'
import {
  RELEASE_LANE_HEIGHT,
  ReleaseLane,
  type ChartRelease,
} from './ReleaseLane'
import { SaveAnnotation } from './SaveAnnotation'
import { ANALYTICS_FILTER_UNSUPPORTED_MESSAGE } from '@/lib/analytics/analytics-filters'
import { useT } from '@/lib/i18n/translate'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  analyticsChangePercent,
  buildAnalyticsChartPoints,
  buildBucketWindows,
  groupAnnotationsByBucket,
  groupByApiBucket,
  type AnalyticsBucketWindow,
  type AnalyticsChartPoint,
} from './chart-series'
import {
  formatDuration,
  formatExactNumber,
  formatNumber,
  formatPercent,
  formatRatio,
  isCompactNumber,
} from './format'

const CURRENT_COLOR = 'var(--chart-brand)'
const PREVIOUS_COLOR = 'var(--muted-foreground)'
const GRADIENT_ID = 'analyticsOverviewGradient'
const SKELETON_GRADIENT_ID = 'analyticsOverviewSkeletonGradient'
const SKELETON_CHART_STROKE = 'var(--muted-foreground)'
const SKELETON_CHART_STROKE_OPACITY = 0.4
const SKELETON_CHART_FILL = 'var(--muted-foreground)'
/** Y-axis room above the highest point. */
const Y_HEADROOM = 1.08
/** Keeps the top of the ~200px plot clear for the notes lane. */
const Y_HEADROOM_WITH_NOTES = 1.22
/** Notes the chart tooltip lists before "+N more". */
const TOOLTIP_NOTES_LIMIT = 3
const CHART_MARGIN = { top: 8, right: 12, left: 0, bottom: 4 }
/** Small outlined actions above the chart, matching the toolbar's buttons. */
const CHART_ACTION_CLASS_NAME =
  'h-7 gap-1.5 border-border bg-transparent px-2.5 text-[12px] text-muted-foreground shadow-none hover:bg-accent hover:text-foreground'
const SKELETON_WAVE = [
  0.42, 0.58, 0.51, 0.68, 0.59, 0.72, 0.64, 0.7, 0.55, 0.74, 0.62, 0.69,
] as const

/** Every overview metric; each one can drive the chart. */
export type AnalyticsChartMetric =
  | 'visitors'
  | 'visits'
  | 'pageviews'
  | 'events'
  | 'users'
  | 'viewsPerVisit'
  | 'bounceRate'
  | 'visitDuration'
  | 'engagementTime'

type SeriesMetric = 'visitors' | 'visits' | 'pageviews' | 'events' | 'users'
type AggregateMetric = Exclude<AnalyticsChartMetric, SeriesMetric>

/**
 * The tabs at the top of the overview: the metrics that matter most for a
 * website (scroll depth stays in the exports). Every tab drives the chart,
 * from one of two sources:
 * - `series`: the API's interval series (visitors, visits, pageviews, events,
 *   users), one request for the whole chart.
 * - `aggregate`: rates and durations only exist on the flat aggregate, so the
 *   chart reads it per bucket window (see `buildBucketWindows`).
 */
const OVERVIEW_METRICS: {
  key: AnalyticsChartMetric
  label: string
  info: AnalyticsMetricInfoKey
  format: (value: number) => string
  source: 'series' | 'aggregate'
  /** Y-axis formatting. */
  axis: 'count' | 'percent' | 'duration' | 'ratio'
  /** Lower is better: flip the change colouring. */
  invert?: boolean
}[] = [
  {
    key: 'visitors',
    label: 'Unique visitors',
    info: 'uniqueVisitors',
    format: formatNumber,
    source: 'series',
    axis: 'count',
  },
  {
    key: 'visits',
    label: 'Visits',
    info: 'visits',
    format: formatNumber,
    source: 'series',
    axis: 'count',
  },
  {
    key: 'pageviews',
    label: 'Pageviews',
    info: 'pageviews',
    format: formatNumber,
    source: 'series',
    axis: 'count',
  },
  {
    key: 'events',
    label: 'Events',
    info: 'events',
    format: formatNumber,
    source: 'series',
    axis: 'count',
  },
  {
    key: 'users',
    label: 'Users',
    info: 'users',
    format: formatNumber,
    source: 'series',
    axis: 'count',
  },
  {
    key: 'viewsPerVisit',
    label: 'Views per visit',
    info: 'viewsPerVisit',
    format: formatRatio,
    source: 'aggregate',
    axis: 'ratio',
  },
  {
    key: 'bounceRate',
    label: 'Bounce rate',
    info: 'bounceRate',
    format: formatPercent,
    source: 'aggregate',
    axis: 'percent',
    invert: true,
  },
  {
    key: 'visitDuration',
    label: 'Visit duration',
    info: 'visitDuration',
    format: formatDuration,
    source: 'aggregate',
    axis: 'duration',
  },
  {
    key: 'engagementTime',
    label: 'Engagement time',
    info: 'engagementTime',
    format: formatDuration,
    source: 'aggregate',
    axis: 'duration',
  },
]

// In display order; the first leads the chart. Flutter's lifecycle events
// never interact, so bounce rate reads oddly on apps. Agents relay from
// servers, where visitors mean little.
const METRICS_BY_TYPE: Record<
  AnalyticsPropertyType,
  readonly AnalyticsChartMetric[]
> = {
  [AnalyticsPropertyType.Web]: OVERVIEW_METRICS.map(({ key }) => key),
  [AnalyticsPropertyType.Mobile]: [
    'visitors',
    'visits',
    'pageviews',
    'events',
    'users',
    'viewsPerVisit',
    'visitDuration',
    'engagementTime',
  ],
  [AnalyticsPropertyType.Agent]: ['events', 'visits', 'users', 'visitDuration'],
}

// Apps have users, sessions and screens rather than visitors, visits and pages.
const MOBILE_TERMS: Partial<
  Record<AnalyticsChartMetric, { label: string; info: AnalyticsMetricInfoKey }>
> = {
  visitors: { label: 'Active users', info: 'activeUsers' },
  visits: { label: 'Sessions', info: 'visits' },
  pageviews: { label: 'Screen views', info: 'screenViews' },
  users: { label: 'Signed-in users', info: 'users' },
  viewsPerVisit: { label: 'Screens/session', info: 'screensPerSession' },
  visitDuration: { label: 'Session length', info: 'visitDuration' },
}

/** Value of a series-backed metric for one bucket. */
function bucketValue(
  metric: SeriesMetric,
  base: AnalyticsChartPoint | undefined,
): number | undefined {
  if (metric === 'visitors') return base?.visitors
  if (metric === 'visits') return base?.sessions
  if (metric === 'events') return base?.events
  if (metric === 'users') return base?.users
  return base?.pageviews
}

function axisFormatter(
  axis: 'count' | 'percent' | 'duration' | 'ratio',
  max: number,
): (value: number) => string {
  if (axis === 'percent') return (value) => `${Math.round(value)}%`
  if (axis === 'duration') return (value) => formatDuration(value)
  if (axis === 'ratio')
    return (value) => (Math.round(value * 10) / 10).toString()
  return createCompactCountAxisTickFormatter(max)
}

/**
 * Spread per-window aggregate results over the bucket grid: the value sits on
 * each window's first bucket; grouped buckets after it stay null and the line
 * connects across them.
 */
function windowValues(
  bucketCount: number,
  windows: readonly AnalyticsBucketWindow[],
  results: readonly (Models.AnalyticsMetric | undefined)[],
  metric: AggregateMetric,
): (number | null)[] {
  const values: (number | null)[] = new Array(bucketCount).fill(null)
  windows.forEach((window, index) => {
    const aggregate = results[index]
    if (aggregate) values[window.index] = aggregate[metric] ?? 0
  })
  return values
}

// ─── Small building blocks ──────────────────────────────────────────────────

function MetricTab({
  label,
  info,
  value,
  format,
  exact,
  previousExact,
  compareLabel,
  change,
  invert,
  isActive,
  unavailable,
  hint,
  detail,
  onClick,
}: {
  label: string
  info: AnalyticsMetricInfoKey
  value: number | undefined
  format: (value: number) => string
  /** Exact digits shown on hover when the displayed value is compact (1.2K). */
  exact?: string
  /** Comparison-window value, formatted for the tooltip. */
  previousExact?: string
  /** "Previous period" / "Same period last year" / custom label. */
  compareLabel?: string
  change: number | undefined
  invert?: boolean
  isActive: boolean
  unavailable: boolean
  /** Shown on hover when the value can't be computed (e.g. filters). */
  hint?: string
  /** Extra tooltip line, e.g. the signed-in share on Users. */
  detail?: string
  /** Omitted for aggregate-only metrics: the tab shows a value, no plot. */
  onClick?: () => void
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const [infoHovered, setInfoHovered] = useState(false)
  const interactive = !!onClick
  // Card-owned tooltip: exact count, the comparison-window number, or why
  // the figure is unavailable. Not on the value itself so hover works
  // anywhere on the metric.
  const comparison =
    previousExact !== undefined && compareLabel
      ? `${t('vs')} ${previousExact} · ${compareLabel}`
      : undefined
  // Compact counts already have an exact line. When comparing, always show
  // the current figure too so the tooltip is a pair, not just the baseline.
  const currentLabel =
    exact ?? (value !== undefined && comparison ? format(value) : undefined)
  const tooltip =
    hint ??
    (currentLabel || comparison || detail
      ? { exact: currentLabel, comparison, detail }
      : undefined)
  const card = (
    <div
      // A div with button semantics, because the info hint inside it is
      // itself a button and buttons cannot be nested.
      {...(interactive
        ? {
            role: 'button',
            tabIndex: 0,
            onClick,
            onKeyDown: (event: KeyboardEvent) => {
              if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault()
                onClick()
              }
            },
            'aria-pressed': isActive,
          }
        : {})}
      className={cn(
        'flex min-w-0 select-none flex-col items-start justify-between gap-0.5 overflow-hidden rounded-md border px-3 py-1.5 text-start transition-colors',
        interactive &&
          'cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
        isActive
          ? 'border-border bg-muted/50'
          : interactive
            ? 'border-transparent hover:bg-muted/30'
            : 'border-transparent',
      )}
    >
      <span className="flex min-w-0 max-w-full items-center gap-1.5 whitespace-nowrap text-[12px] text-muted-foreground">
        {isActive ? <ChartSeriesDot color={CURRENT_COLOR} /> : null}
        <span
          className="line-clamp-2 whitespace-normal leading-[1.25]"
          title={label}
        >
          {label}
        </span>
        <span
          onPointerEnter={() => setInfoHovered(true)}
          onPointerLeave={() => setInfoHovered(false)}
        >
          <MetricInfo info={info} />
        </span>
      </span>
      <span className="flex items-baseline gap-x-2 whitespace-nowrap">
        {unavailable || value === undefined ? (
          <span className="text-[20px] font-semibold text-muted-foreground">
            -
          </span>
        ) : (
          <>
            <AnimatedCounter
              value={value}
              formatDisplay={format}
              className={cn(
                'text-[20px] font-semibold',
                isActive || !interactive
                  ? 'text-foreground'
                  : 'text-foreground/80',
                USAGE_CHART_FADE_IN_CLASS_NAME,
              )}
            />
            <ChangeBadge change={change} invert={invert} />
          </>
        )}
      </span>
    </div>
  )

  if (!tooltip) return card

  return (
    <UiTooltip open={open && !infoHovered} onOpenChange={setOpen}>
      <TooltipTrigger asChild>{card}</TooltipTrigger>
      <TooltipContent
        side="top"
        className={cn('text-[12px]', !hint && 'tabular-nums')}
      >
        {typeof tooltip === 'string' ? (
          tooltip
        ) : (
          <span className="flex flex-col gap-0.5">
            {tooltip.exact ? <span>{tooltip.exact}</span> : null}
            {tooltip.comparison ? (
              <span
                className={tooltip.exact ? 'text-background/70' : undefined}
              >
                {tooltip.comparison}
              </span>
            ) : null}
            {tooltip.detail ? (
              <span
                className={
                  tooltip.exact || tooltip.comparison
                    ? 'text-background/70'
                    : undefined
                }
              >
                {tooltip.detail}
              </span>
            ) : null}
          </span>
        )}
      </TooltipContent>
    </UiTooltip>
  )
}

function ChartArea({ children }: { children: ReactNode }) {
  return (
    <div
      className={cn(overviewChartPanelBodyClass, FORCE_LTR_CLASS)}
      style={{ height: OVERVIEW_CHART_HEIGHT }}
    >
      <div className={overviewChartPanelChartAreaClass}>
        <div className={overviewChartPanelChartFillClass}>{children}</div>
      </div>
    </div>
  )
}

// ─── Overview ───────────────────────────────────────────────────────────────

type AnalyticsOverviewProps = {
  projectId: string
  propertyId: string
  /** Picker selection; drives the axis labels. */
  dateRange: DateRange
  /** Chart brush selection. */
  onDateRangeChange: (range: DateRange | undefined) => void
  range: AnalyticsRange
  interval: AnalyticsChartInterval
  activeSeries: AnalyticsChartMetric
  onActiveSeriesChange: (series: AnalyticsChartMetric) => void
  /** Loader-prefetched aggregate for the default window, if any. */
  fallbackStats?: Models.AnalyticsMetric
  /** Loader-prefetched series for the default window, if any. */
  fallbackSeries?: { points: Models.AnalyticsMetric[]; total: number }
  compareMode: AnalyticsCompareMode
  /** Resolved comparison window; `null` when comparison is off. */
  comparisonRange: AnalyticsRange | null
  /** "Try again" in the chart's error state. */
  onRefresh: () => void
  /** Include the Users tab (see useShowUsersPanel). */
  showUsers: boolean
  type: AnalyticsPropertyType
  /** Add, edit and delete chart notes. */
  canAnnotate: boolean
  /** App versions, drawn as markers on the day each was first seen. */
  releases?: readonly AnalyticsRelease[]
}

/**
 * Full-width traffic overview: property-wide series totals (clicking one
 * switches the plotted series) with period-over-period change, the time
 * series against the comparison window.
 *
 * The controls (filters, interval, date range, comparison, refresh) live in
 * the page's ServiceHeader toolbar, like every other detail view.
 */
export function AnalyticsOverview({
  projectId,
  propertyId,
  dateRange,
  onDateRangeChange,
  range,
  interval,
  activeSeries,
  onActiveSeriesChange,
  fallbackStats,
  fallbackSeries,
  compareMode,
  comparisonRange,
  onRefresh,
  showUsers,
  type,
  canAnnotate,
  releases,
}: AnalyticsOverviewProps) {
  const t = useT()
  const [hasRevealed, setHasRevealed] = useState(false)
  const isComparing = comparisonRange !== null
  const { isCloud } = useConsoleProfile()
  // Hooks can't be conditional: with comparison off, pass a null property ID
  // so the comparison queries stay disabled, and any range as a placeholder.
  const comparePropertyId = isComparing ? propertyId : null
  const compareRange = comparisonRange ?? range
  const compareLabel = t(compareModeLabel(compareMode))
  const compareRangeLabel = comparisonRange
    ? formatAnalyticsRangeLabel(comparisonRange)
    : ''

  // ── Filters ──
  const { filters } = useAnalyticsFilters()

  // ── Data ──
  const {
    stats: statsFromHook,
    error: statsError,
    unsupported: statsUnsupported,
  } = useAnalyticsStats(projectId, propertyId, range, filters)
  // The loader's prefetch is unfiltered, so only use it without filters.
  const stats =
    statsFromHook ?? (filters.length === 0 ? fallbackStats : undefined)
  const { stats: comparisonStats } = useAnalyticsStats(
    projectId,
    comparePropertyId,
    compareRange,
    filters,
  )
  const previousStats = isComparing ? comparisonStats : undefined

  const {
    data: seriesFromHook,
    isLoading: seriesLoading,
    error: seriesError,
  } = useAnalyticsEventMetrics(
    projectId,
    propertyId,
    null,
    range,
    interval,
    filters,
  )
  // The loader's prefetch is unfiltered, so only use it without filters.
  const seriesData =
    seriesFromHook ?? (filters.length === 0 ? fallbackSeries : undefined)
  const { data: comparisonSeriesData } = useAnalyticsEventMetrics(
    projectId,
    comparePropertyId,
    null,
    compareRange,
    interval,
    filters,
  )
  const previousSeriesData = isComparing ? comparisonSeriesData : undefined
  const historySummarizedExcluded =
    seriesFromHook?.summarizedExcluded === true ||
    previousSeriesData?.summarizedExcluded === true
  const historyImportedExcluded =
    seriesFromHook?.importedExcluded === true ||
    previousSeriesData?.importedExcluded === true
  const historySummarized =
    seriesFromHook?.summarized === true ||
    previousSeriesData?.summarized === true
  // Imported days all come before live ones, so the 180-day notice covers them too.
  const historyNotice = historySummarizedExcluded
    ? t('This view covers the last 180 days only')
    : historyImportedExcluded
      ? interval === '1h'
        ? t('Imported data is only available by day')
        : t("Imported data isn't included with these filters")
      : historySummarized
        ? t('Days older than 180 days show daily totals')
        : null

  // `users` counts identified traffic only, so it stays hidden on properties
  // that never record a user ID rather than showing a permanent 0.
  const metrics = METRICS_BY_TYPE[type]
    .filter((key) => showUsers || key !== 'users')
    .map((key) => OVERVIEW_METRICS.find((metric) => metric.key === key)!)
    .map((metric) =>
      type === AnalyticsPropertyType.Mobile
        ? { ...metric, ...MOBILE_TERMS[metric.key] }
        : metric,
    )

  // Aggregate metrics can't be read with some filters, so while one is
  // active the chart falls back to the first tab (the tab explains why).
  const requestedMetric =
    metrics.find((metric) => metric.key === activeSeries) ?? metrics[0]
  const activeMetric =
    requestedMetric.source === 'aggregate' && statsUnsupported
      ? metrics[0]
      : requestedMetric
  // Monitors read the project's metered analytics usage, which only Cloud records.
  const alertMetric =
    isCloud &&
    (activeMetric.key === 'pageviews' || activeMetric.key === 'events')
      ? (`analytics.${activeMetric.key}` as const)
      : undefined

  const chartPoints = useMemo(
    () => buildAnalyticsChartPoints(seriesData?.points ?? [], range, interval),
    [seriesData, range, interval],
  )
  const { annotations } = useAnalyticsAnnotations(projectId, propertyId, range)
  const annotationBuckets = useMemo(
    () => groupAnnotationsByBucket(chartPoints, annotations, interval),
    [chartPoints, annotations, interval],
  )
  const releaseBuckets = useMemo(
    () =>
      groupByApiBucket(
        chartPoints,
        (releases ?? []).map((release) => ({
          date: release.firstSeen ?? '',
          version: release.value,
        })),
        interval,
        range.startAt,
      ),
    [chartPoints, releases, interval, range.startAt],
  )
  const [showReleases, setShowReleases] = useState(true)
  // When labels collide, the newest release keeps its name, then the most used.
  const releasePriority = useMemo(() => {
    const used = new Map(
      (releases ?? []).map((release) => [release.value, release.visitors]),
    )
    const newest = [...(releases ?? [])]
      .filter((release) => release.firstSeen)
      .sort(
        (a, b) =>
          new Date(b.firstSeen ?? 0).getTime() -
          new Date(a.firstSeen ?? 0).getTime(),
      )[0]?.value
    return (release: ChartRelease) =>
      release.version === newest
        ? Number.POSITIVE_INFINITY
        : (used.get(release.version) ?? 0)
  }, [releases])
  const releaseDays = useMemo(
    () => chartPoints.map((point) => format(point.day, 'yyyy-MM-dd')),
    [chartPoints],
  )
  const { project } = useProject(projectId)
  const authorIds = useMemo(
    () =>
      [
        ...new Set(annotations.map((note) => note.userId).filter(Boolean)),
      ].sort(),
    [annotations],
  )
  const { authors } = useAnalyticsAnnotationAuthors(project?.teamId, authorIds)
  const showNotesLane = canAnnotate || annotationBuckets.size > 0
  const [noteDraft, setNoteDraft] = useState<{
    annotation?: Models.AnalyticsAnnotation
    date: string
  } | null>(null)
  const [deletingNote, setDeletingNote] =
    useState<Models.AnalyticsAnnotation | null>(null)
  const deleteNote = useDeleteAnalyticsAnnotation(projectId, propertyId)
  // A drag that zooms the range also ends in a click, which must not add a note.
  const brushCommitted = useRef(false)

  const previousPoints = useMemo(
    () =>
      previousSeriesData && comparisonRange
        ? buildAnalyticsChartPoints(
            previousSeriesData.points,
            comparisonRange,
            interval,
          )
        : [],
    [previousSeriesData, comparisonRange, interval],
  )

  // ── Aggregate-backed metrics: one flat read per bucket window ──
  // Only fetched while one of those metrics is plotted. Each window reuses
  // the stats query options, so windows are cached and refreshed like the
  // rest of the page.
  const plotsAggregate = activeMetric.source === 'aggregate'
  const windows = useMemo(
    () => buildBucketWindows(chartPoints, range),
    [chartPoints, range],
  )
  // The comparison grid is built from the range alone (no data needed), so
  // its windows exist before the comparison series loads.
  const comparisonGrid = useMemo(
    () =>
      comparisonRange
        ? buildAnalyticsChartPoints([], comparisonRange, interval)
        : [],
    [comparisonRange, interval],
  )
  const comparisonWindows = useMemo(
    () =>
      comparisonRange
        ? buildBucketWindows(comparisonGrid, comparisonRange)
        : [],
    [comparisonGrid, comparisonRange],
  )
  const windowResults = useQueries({
    queries: windows.map((window) =>
      analyticsStatsQueryOptions(
        projectId,
        plotsAggregate ? propertyId : null,
        window.range,
        filters,
      ),
    ),
  })
  const comparisonWindowResults = useQueries({
    queries: comparisonWindows.map((window) =>
      analyticsStatsQueryOptions(
        projectId,
        plotsAggregate && isComparing ? propertyId : null,
        window.range,
        filters,
      ),
    ),
  })
  const windowData = windowResults.map((result) => result.data)
  const comparisonWindowData = comparisonWindowResults.map(
    (result) => result.data,
  )
  const windowsSettled =
    windowResults.length > 0 &&
    windowResults.every((result) => result.data !== undefined || result.isError)
  const comparisonWindowsSettled =
    comparisonWindowResults.length === 0 ||
    comparisonWindowResults.every(
      (result) => result.data !== undefined || result.isError,
    )
  const windowsError = windowResults.find((result) => result.isError)?.error

  const hasSeries =
    activeMetric.source === 'aggregate'
      ? windowsSettled
      : seriesData !== undefined
  const comparisonReady =
    !isComparing ||
    (activeMetric.source === 'aggregate'
      ? comparisonWindowsSettled
      : previousSeriesData !== undefined)
  // First paint waits for the current series and, when compare is on (the
  // default), the comparison series too. Otherwise the dashed previous-period
  // line lands from cache first, then the area remounts onto the full series.
  const bothReady = hasSeries && comparisonReady
  if (bothReady && !hasRevealed) {
    setHasRevealed(true)
  }
  const revealed = hasRevealed || bothReady
  const loadError =
    activeMetric.source === 'aggregate'
      ? (windowsError ?? statsError)
      : (statsError ?? seriesError)
  const showError = !!loadError && !hasSeries
  const showSkeleton = !showError && !revealed
  const showComparisonLine = isComparing && comparisonReady && !showSkeleton
  // Version labels sit in a row above the plot. The row stays while they are
  // hidden, so toggling them never resizes the plot.
  const chartMargin =
    releaseBuckets.size > 0
      ? { ...CHART_MARGIN, top: RELEASE_LANE_HEIGHT }
      : CHART_MARGIN

  // The comparison window is aligned by bucket index, so the dashed line sits
  // under the matching hour / day of the current window. A custom window of a
  // different length simply runs short or is cut off.
  // Computed per render: `useQueries` returns fresh arrays each time, so a
  // memo would never hit, and the grid is small (≤ a few hundred points).
  const metricKey = activeMetric.key
  const currentValues: (number | null)[] =
    activeMetric.source === 'aggregate'
      ? windowValues(
          chartPoints.length,
          windows,
          windowData,
          metricKey as AggregateMetric,
        )
      : chartPoints.map(
          (point) => bucketValue(metricKey as SeriesMetric, point) ?? 0,
        )
  const previousValues: (number | null)[] = !showComparisonLine
    ? []
    : activeMetric.source === 'aggregate'
      ? windowValues(
          comparisonGrid.length,
          comparisonWindows,
          comparisonWindowData,
          metricKey as AggregateMetric,
        )
      : previousPoints.map(
          (point) => bucketValue(metricKey as SeriesMetric, point) ?? null,
        )
  const chartData = chartPoints.map((point, index) => ({
    ...point,
    value: showSkeleton
      ? SKELETON_WAVE[index % SKELETON_WAVE.length]
      : (currentValues[index] ?? null),
    previous: showComparisonLine ? (previousValues[index] ?? null) : undefined,
    previousFullDate: (previousPoints[index] ?? comparisonGrid[index])
      ?.fullDate,
  }))

  // Tab numbers come from the property-wide flat aggregate, which
  // deduplicates visitors / visits across the whole window (summing a daily
  // series would count a returning visitor once per day). Summed buckets are
  // only a fallback while the aggregate loads, or when a filter rules it out.
  const sum = (
    points: AnalyticsChartPoint[],
    key: 'visitors' | 'sessions' | 'pageviews' | 'events',
  ) => points.reduce((total, point) => total + point[key], 0)
  const metricTotal = (
    key: AnalyticsChartMetric,
    aggregate: Models.AnalyticsMetric | undefined,
    base: AnalyticsChartPoint[],
    hasBase: boolean,
  ): number | undefined => {
    if (aggregate) return aggregate[key] ?? 0
    if (key === 'visitors') return hasBase ? sum(base, 'visitors') : undefined
    if (key === 'visits') return hasBase ? sum(base, 'sessions') : undefined
    if (key === 'pageviews') return hasBase ? sum(base, 'pageviews') : undefined
    if (key === 'events') return hasBase ? sum(base, 'events') : undefined
    return undefined // bounce rate / duration only exist on the aggregate
  }

  const isEmpty =
    !showSkeleton && hasSeries && chartData.every((point) => !point.value)

  // ── Chart helpers ──
  const brushPoints = useMemo(
    () => chartPoints.map((point) => ({ date: point.date, day: point.day })),
    [chartPoints],
  )
  const {
    canSelect,
    isSelecting,
    brushLeft,
    brushRight,
    surfaceClassName,
    chartProps,
  } = useUsageChartBrushSelect({
    points: brushPoints,
    chartInterval: interval,
    onDateRangeChange: (next) => {
      brushCommitted.current = true
      onDateRangeChange(next)
    },
  })

  const axisMax = chartData.reduce(
    (max, point) => Math.max(max, point.value ?? 0, point.previous ?? 0),
    0,
  )
  const yAxisTickFormatter = axisFormatter(activeMetric.axis, axisMax)

  // Ingestion derives a signed-in visitor's ID from the user ID, so users per
  // visitor approximates the signed-in share. Aggregate only: no filtered fallback.
  const signedInShare =
    showUsers && stats && !statsUnsupported && stats.visitors > 0
      ? Math.min(100, ((stats.users ?? 0) / stats.visitors) * 100)
      : undefined
  const signedInDetail =
    signedInShare === undefined
      ? undefined
      : `${formatPercent(signedInShare)} ${t('of visitors signed in')}`

  const activeSeriesLabel = t(activeMetric.label)

  // ── Metric tabs ──
  const tabs = metrics.map((metric) => {
    const value = metricTotal(
      metric.key,
      stats,
      chartPoints,
      seriesData !== undefined,
    )
    const previous = isComparing
      ? metricTotal(
          metric.key,
          previousStats,
          previousPoints,
          previousSeriesData !== undefined,
        )
      : undefined
    // Aggregate-only metrics can't be shown with some filters; say so rather
    // than quietly showing unfiltered numbers.
    const blockedByFilter = metric.source === 'aggregate' && statsUnsupported
    // Per-bucket distinct users don't add up to a range total, so Users has
    // no fallback total; its chart still plots per bucket.
    const totalBlocked = metric.key === 'users' && statsUnsupported
    return {
      ...metric,
      value,
      previous,
      change: isComparing ? analyticsChangePercent(value, previous) : undefined,
      unavailable: value === undefined,
      hint:
        blockedByFilter || totalBlocked
          ? t(ANALYTICS_FILTER_UNSUPPORTED_MESSAGE)
          : undefined,
      blockedByFilter,
    }
  })

  return (
    <div className="w-full">
      {/* Active filters, removable in place. Hidden when none. */}
      <AnalyticsFilterChips />

      {/* Series totals. Filters, interval, date range, comparison and
          refresh live in the standard ServiceHeader toolbar above. */}
      <div className="border-b border-border px-4 py-3 sm:px-6">
        {/* One row on wide screens; wraps to 4 / 2 columns. */}
        <div
          className={cn(
            '-mx-3 grid min-w-0 grid-cols-2 gap-1 sm:grid-cols-4',
            tabs.length > 8 ? 'xl:grid-cols-9' : 'xl:grid-cols-8',
          )}
        >
          {tabs.map((tab) => (
            <MetricTab
              key={tab.key}
              label={t(tab.label)}
              info={tab.info}
              value={tab.value}
              format={tab.format}
              exact={
                tab.axis === 'count' && isCompactNumber(tab.value)
                  ? formatExactNumber(tab.value)
                  : undefined
              }
              previousExact={
                tab.previous === undefined
                  ? undefined
                  : tab.axis === 'count'
                    ? formatExactNumber(tab.previous)
                    : tab.format(tab.previous)
              }
              compareLabel={isComparing ? compareLabel : undefined}
              change={tab.change}
              invert={tab.invert}
              isActive={activeMetric.key === tab.key}
              unavailable={tab.unavailable}
              hint={tab.hint}
              detail={tab.key === 'users' ? signedInDetail : undefined}
              onClick={
                tab.blockedByFilter
                  ? undefined
                  : () => onActiveSeriesChange(tab.key)
              }
            />
          ))}
        </div>
      </div>

      {/* Chart */}
      <div className="border-b border-border px-4 pb-4 pt-4 sm:px-6">
        <div className="mb-3 flex min-h-5 flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <div className="flex items-center gap-1.5">
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: CURRENT_COLOR }}
              />
              <span className="text-[12px] text-muted-foreground">
                {activeSeriesLabel}
                {activeMetric.key === 'users' && signedInDetail ? (
                  <span className="text-muted-foreground/70">
                    {' '}
                    · {signedInDetail}
                  </span>
                ) : null}
              </span>
            </div>
            {showComparisonLine ? (
              <div className="flex items-center gap-1.5">
                <span
                  className="h-0 w-3 border-t-2 border-dashed"
                  style={{ borderColor: PREVIOUS_COLOR }}
                />
                <span className="text-[12px] text-muted-foreground">
                  {compareLabel}
                  {compareRangeLabel ? (
                    <span className="text-muted-foreground/70">
                      {' '}
                      · {compareRangeLabel}
                    </span>
                  ) : null}
                </span>
              </div>
            ) : null}
            {releaseBuckets.size > 0 ? (
              <button
                type="button"
                aria-pressed={showReleases}
                title={showReleases ? t('Hide releases') : t('Show releases')}
                onClick={() => setShowReleases((shown) => !shown)}
                className={cn(
                  'flex items-center gap-1.5 rounded-sm text-[12px] text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
                  !showReleases && 'line-through opacity-60',
                )}
              >
                <span className="size-2 rounded-[2px] bg-amber-500" />
                {t('Releases')}
              </button>
            ) : null}
            {annotationBuckets.size > 0 ? (
              <div className="flex items-center gap-1.5">
                <span className="flex size-4 items-center justify-center rounded-full border border-foreground/20 bg-background text-foreground">
                  <MessageSquareText className="size-2.5" aria-hidden />
                </span>
                <span className="text-[12px] text-muted-foreground">
                  {t('Notes')}
                </span>
              </div>
            ) : null}
            {historyNotice ? (
              <div
                className="flex items-center gap-1.5"
                data-testid="analytics-history-notice"
                title={
                  historySummarizedExcluded
                    ? t(
                        'Hourly charts and some filters need event detail, which is kept for 180 days.',
                      )
                    : undefined
                }
              >
                <Info className="size-3.5 text-muted-foreground" aria-hidden />
                <span className="text-[12px] text-muted-foreground">
                  {historyNotice}
                </span>
              </div>
            ) : null}
          </div>
          <div className="flex items-center gap-1">
            {canAnnotate ? (
              <Button
                variant="outline"
                size="sm"
                className={CHART_ACTION_CLASS_NAME}
                onClick={() =>
                  setNoteDraft({
                    date: new Date(
                      Math.min(Date.now(), new Date(range.endAt).getTime()),
                    ).toISOString(),
                  })
                }
              >
                <MessageSquarePlus className="size-3.5" />
                {t('Add note')}
              </Button>
            ) : null}
            {alertMetric ? (
              <Button
                asChild
                variant="outline"
                size="sm"
                className={CHART_ACTION_CLASS_NAME}
              >
                <Link
                  to="/projects/$projectId/monitors"
                  params={{ projectId }}
                  search={{ metric: alertMetric }}
                >
                  <BellRing className="size-3.5" />
                  {t('Alert me')}
                </Link>
              </Button>
            ) : null}
          </div>
        </div>

        <ChartArea>
          {showError ? (
            <div className={overviewChartPanelErrorClass}>
              <p className="text-[13px] font-medium text-foreground">
                {t('Could not load analytics data')}
              </p>
              <p className="max-w-md text-[12px] text-muted-foreground">
                {loadError instanceof Error
                  ? loadError.message
                  : t('Something went wrong')}
              </p>
              <Button variant="outline" size="sm" onClick={onRefresh}>
                {t('Try again')}
              </Button>
            </div>
          ) : (
            <div
              key={showSkeleton ? 'skeleton' : 'data'}
              className={cn(
                surfaceClassName,
                'relative',
                // While the "Add note" chip shows, a click adds the note.
                'has-[[data-annotation-add]]:cursor-pointer',
                showSkeleton && 'pointer-events-none',
                !showSkeleton && USAGE_CHART_FADE_IN_CLASS_NAME,
              )}
              aria-busy={showSkeleton || undefined}
              onPointerDownCapture={() => {
                brushCommitted.current = false
              }}
              aria-label={
                showSkeleton
                  ? t('Loading analytics data')
                  : canSelect
                    ? t('Drag on the chart to select a date range')
                    : undefined
              }
            >
              <ResponsiveContainer
                {...USAGE_CHART_RESPONSIVE_CONTAINER_PROPS}
                minHeight={OVERVIEW_CHART_HEIGHT}
              >
                <ComposedChart
                  data={chartData}
                  margin={chartMargin}
                  // Recharts defaults its wrapper to `cursor: default`; take the
                  // surface's resize or add-note pointer instead.
                  style={{ cursor: 'inherit' }}
                  {...chartProps}
                  onClick={
                    canAnnotate && !showSkeleton
                      ? (state) => {
                          const point =
                            chartPoints[Number(state.activeTooltipIndex)]
                          if (!point || brushCommitted.current) return
                          setNoteDraft({ date: point.day.toISOString() })
                        }
                      : undefined
                  }
                >
                  <defs>
                    {showSkeleton ? (
                      <linearGradient
                        id={SKELETON_GRADIENT_ID}
                        x1="0"
                        y1="0"
                        x2="0"
                        y2="1"
                      >
                        <stop
                          offset="0%"
                          stopColor={SKELETON_CHART_FILL}
                          stopOpacity={0.14}
                        />
                        <stop
                          offset="100%"
                          stopColor={SKELETON_CHART_FILL}
                          stopOpacity={0.02}
                        />
                      </linearGradient>
                    ) : (
                      <linearGradient
                        id={GRADIENT_ID}
                        x1="0"
                        y1="0"
                        x2="0"
                        y2="1"
                      >
                        <stop
                          offset="0%"
                          stopColor={CURRENT_COLOR}
                          stopOpacity={0.2}
                        />
                        <stop
                          offset="100%"
                          stopColor={CURRENT_COLOR}
                          stopOpacity={0}
                        />
                      </linearGradient>
                    )}
                  </defs>
                  <CartesianGrid
                    strokeDasharray="3 3"
                    stroke="var(--border)"
                    vertical={false}
                  />
                  <UsageChartXAxis
                    points={brushPoints}
                    dateRange={dateRange}
                    chartInterval={interval}
                  />
                  <UsageChartYAxis
                    tickFormatter={yAxisTickFormatter}
                    allowDecimals={activeMetric.axis !== 'count'}
                    domain={[
                      0,
                      (dataMax: number) =>
                        Math.ceil(
                          dataMax *
                            (showNotesLane
                              ? Y_HEADROOM_WITH_NOTES
                              : Y_HEADROOM),
                        ) || 1,
                    ]}
                  />
                  <Tooltip
                    {...CHART_ANIMATION_DISABLED}
                    // Below the notes lane, so it never covers a badge or the add chip.
                    position={
                      showNotesLane
                        ? { y: chartMargin.top + ANNOTATION_LANE_HEIGHT }
                        : undefined
                    }
                    cursor={
                      !showSkeleton && !isSelecting ? (
                        <AnnotationCursor
                          notedIndexes={annotationBuckets}
                          canAdd={canAnnotate}
                        />
                      ) : (
                        false
                      )
                    }
                    content={({ active, payload, label }) => {
                      if (
                        showSkeleton ||
                        isSelecting ||
                        !active ||
                        !payload?.length
                      ) {
                        return null
                      }
                      const point = payload[0]?.payload as
                        | (typeof chartData)[number]
                        | undefined
                      if (!point) return null
                      const notes = annotationBuckets.get(Number(label)) ?? []
                      const released = showReleases
                        ? (releaseBuckets.get(Number(label)) ?? [])
                        : []
                      return (
                        <div className="min-w-[180px] max-w-[280px] rounded-md border border-border bg-popover px-3 py-2">
                          <p className="mb-1.5 text-[11px] text-muted-foreground">
                            {point.fullDate}
                          </p>
                          <div className="flex items-center justify-between gap-6">
                            <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                              <ChartSeriesDot color={CURRENT_COLOR} />
                              {activeSeriesLabel}
                            </span>
                            <span className="text-[13px] font-medium tabular-nums text-foreground">
                              {point.value == null
                                ? '–'
                                : activeMetric.format(point.value)}
                            </span>
                          </div>
                          {showComparisonLine && point.previous != null ? (
                            <>
                              <div className="mt-1 flex items-center justify-between gap-6">
                                <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                                  <span
                                    className="h-0 w-2 border-t-2 border-dashed"
                                    style={{ borderColor: PREVIOUS_COLOR }}
                                  />
                                  {point.previousFullDate ?? compareLabel}
                                </span>
                                <span className="text-[13px] tabular-nums text-muted-foreground">
                                  {activeMetric.format(point.previous)}
                                </span>
                              </div>
                              <div className="mt-1.5 flex justify-end border-t border-border pt-1.5">
                                <ChangeBadge
                                  change={analyticsChangePercent(
                                    point.value,
                                    point.previous,
                                  )}
                                  invert={activeMetric.invert}
                                />
                              </div>
                            </>
                          ) : null}
                          {released.length > 0 ? (
                            <p className="mt-2 flex gap-1.5 border-t border-border pt-2 text-[12px] text-foreground">
                              <span className="mt-[5px] size-2 shrink-0 rounded-[2px] bg-amber-500" />
                              <span className="min-w-0 break-words">
                                {t('First seen')}:{' '}
                                <span className="font-mono">
                                  {released
                                    .map((release) => release.version)
                                    .join(', ')}
                                </span>
                              </span>
                            </p>
                          ) : null}
                          {notes.length > 0 ? (
                            <div className="mt-2 space-y-1.5 border-t border-border pt-2">
                              {notes
                                .slice(0, TOOLTIP_NOTES_LIMIT)
                                .map((note) => (
                                  <p
                                    key={note.$id}
                                    className="flex gap-1.5 text-[12px] text-foreground"
                                  >
                                    <MessageSquareText
                                      className="mt-0.5 size-3 shrink-0 text-muted-foreground"
                                      aria-hidden
                                    />
                                    <span className="line-clamp-2 min-w-0 break-words">
                                      {note.content}
                                    </span>
                                  </p>
                                ))}
                              {notes.length > TOOLTIP_NOTES_LIMIT ? (
                                <p className="ps-[18px] text-[11px] text-muted-foreground">
                                  {t('+{count} more').replace(
                                    '{count}',
                                    String(notes.length - TOOLTIP_NOTES_LIMIT),
                                  )}
                                </p>
                              ) : null}
                            </div>
                          ) : null}
                        </div>
                      )
                    }}
                  />
                  {showComparisonLine ? (
                    <Line
                      type="monotone"
                      dataKey="previous"
                      connectNulls
                      stroke={PREVIOUS_COLOR}
                      strokeOpacity={0.5}
                      strokeWidth={1.5}
                      strokeDasharray="4 4"
                      dot={false}
                      activeDot={false}
                      {...CHART_ANIMATION_DISABLED}
                    />
                  ) : null}
                  <Area
                    type="monotone"
                    dataKey="value"
                    // Grouped aggregate windows leave gaps between points.
                    connectNulls
                    stroke={
                      showSkeleton ? SKELETON_CHART_STROKE : CURRENT_COLOR
                    }
                    strokeOpacity={
                      showSkeleton ? SKELETON_CHART_STROKE_OPACITY : undefined
                    }
                    strokeWidth={2}
                    fill={
                      showSkeleton
                        ? `url(#${SKELETON_GRADIENT_ID})`
                        : `url(#${GRADIENT_ID})`
                    }
                    dot={false}
                    activeDot={
                      showSkeleton
                        ? false
                        : {
                            r: 4,
                            fill: CURRENT_COLOR,
                            stroke: 'var(--background)',
                            strokeWidth: 2,
                          }
                    }
                    {...CHART_ANIMATION_DISABLED}
                  />
                  {showSkeleton || !showReleases ? null : (
                    <ReleaseLane
                      groups={releaseBuckets}
                      count={chartPoints.length}
                      priority={releasePriority}
                      days={releaseDays}
                    />
                  )}
                  {showSkeleton
                    ? null
                    : [...annotationBuckets].map(([index, notes]) => (
                        <ReferenceLine
                          key={notes[0].$id}
                          x={index}
                          {...ANNOTATION_LINE_PROPS}
                          label={{
                            content: ({ viewBox }) => {
                              const { x = 0, y = 0 } = (viewBox ?? {}) as {
                                x?: number
                                y?: number
                              }
                              return (
                                <AnnotationMarker
                                  x={x}
                                  y={y}
                                  annotations={notes}
                                  authors={authors}
                                  canWrite={canAnnotate}
                                  onEdit={(annotation) =>
                                    setNoteDraft({
                                      annotation,
                                      date: annotation.date,
                                    })
                                  }
                                  onDelete={setDeletingNote}
                                  onAdd={() => {
                                    const point = chartPoints[index]
                                    if (point) {
                                      setNoteDraft({
                                        date: point.day.toISOString(),
                                      })
                                    }
                                  }}
                                />
                              )
                            },
                          }}
                        />
                      ))}
                  <UsageChartBrushReferenceArea
                    left={brushLeft}
                    right={brushRight}
                  />
                </ComposedChart>
              </ResponsiveContainer>
              {isEmpty && !seriesLoading ? (
                <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
                  <p className="text-[13px] font-medium text-muted-foreground">
                    {t('No data in this range')}
                  </p>
                  <p className="mt-1 text-[12px] text-muted-foreground/70">
                    {t('Try a wider date range or fewer filters.')}
                  </p>
                </div>
              ) : null}
            </div>
          )}
        </ChartArea>
      </div>

      {canAnnotate ? (
        <>
          <SaveAnnotation
            open={noteDraft !== null}
            onOpenChange={(open) => {
              if (!open) setNoteDraft(null)
            }}
            projectId={projectId}
            propertyId={propertyId}
            annotation={noteDraft?.annotation}
            date={noteDraft?.date ?? range.endAt}
          />
          <ConfirmActionDialog
            open={deletingNote !== null}
            onOpenChange={(open) => {
              if (!open) setDeletingNote(null)
            }}
            title={t('Delete note')}
            description={t('The note is removed from the chart for everyone.')}
            confirmLabel={t('Delete')}
            confirmVariant="destructive"
            isConfirming={deleteNote.isPending}
            onConfirm={() => {
              if (!deletingNote) return
              deleteNote.mutate(deletingNote.$id, {
                onSuccess: () => {
                  toast.success(t('Note deleted'))
                  setDeletingNote(null)
                },
                onError: (error) => toast.error(getErrorMessage(error)),
              })
            }}
          />
        </>
      ) : null}
    </div>
  )
}
