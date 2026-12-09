import { useMemo, useState, type KeyboardEvent } from 'react'
import { useQueries } from '@tanstack/react-query'
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts'
import { Tag } from 'lucide-react'
import {
  addDays,
  max as latestOf,
  min as earliestOf,
  startOfDay,
} from 'date-fns'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import { FORCE_LTR_CLASS } from '@/lib/layout/force-ltr'
import { USAGE_CHART_FADE_IN_CLASS_NAME } from '@/lib/usage/usage-chart-loading'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  analyticsPropFilterAttribute,
  equalFilterEntry,
  type AnalyticsFilter,
} from '@/lib/analytics/analytics-filters'
import {
  ANALYTICS_APP_VERSION_PROP,
  analyticsEventMetricsQueryOptions,
  type AnalyticsChartInterval,
  type AnalyticsRange,
  type AnalyticsRelease,
} from '@/lib/react-query/hooks'
import {
  BreakdownHeader,
  BreakdownMessage,
  BreakdownSkeleton,
} from './BreakdownPanel'
import { AnalyticsFilterChips } from './AnalyticsFilterChips'
import {
  analyticsChangePercent,
  buildAnalyticsChartPoints,
} from './chart-series'
import { formatNumber, formatPercent, formatRatio } from './format'

const VERSION_ATTRIBUTE = analyticsPropFilterAttribute(
  ANALYTICS_APP_VERSION_PROP,
)

/** Versions the adoption chart draws on their own; the rest are "Older versions". */
const CHARTED_VERSIONS = 4
/** Oldest charted version first: the newest always takes the brand color. */
const VERSION_COLORS = [
  'var(--chart-1)',
  'var(--chart-2)',
  'var(--chart-4)',
  'var(--chart-brand)',
] as const
const OLDER_COLOR = 'var(--muted-foreground)'
const OLDER_OPACITY = 0.22
const SHARE_TICKS = [0, 25, 50, 75, 100]
const ADOPTION_CHART_HEIGHT = 260
/** Fewest days the adoption chart shows when it zooms in on a rollout. */
const ADOPTION_MIN_DAYS = 7

/** The newest release counts as adopted once it has half the active users. */
const ADOPTED_SHARE = 50
/** A release first seen in the range that never got this share was skipped. */
const LOW_ADOPTION_SHARE = 5
/** Days a release must stay the newest before low adoption counts against it. */
const LOW_ADOPTION_MIN_DAYS = 3
/** A ratio this much below the release before reads as a regression. */
const REGRESSION_PERCENT = -10
const SKELETON_ROWS = 6
/** Rows the table shows at first, and adds with each "Show more". */
const PAGE_ROWS = 10

type Ratio = {
  label: string
  value: (release: AnalyticsRelease) => number | null
}

// Ratios, not counts: a version released mid-range has had fewer days to
// gather users, so its counts trail the one before it by construction.
const RATIOS: Ratio[] = [
  {
    label: 'Sessions per user',
    value: (release) =>
      release.visitors > 0 ? release.sessions / release.visitors : null,
  },
  {
    label: 'Events per session',
    value: (release) =>
      release.sessions > 0 ? release.events / release.sessions : null,
  },
]

type Stage = 'adopted' | 'rolling' | 'superseded' | 'low'

const STAGES: Record<
  Stage,
  { label: string; variant: 'success' | 'processing' | 'inactive' | 'warning' }
> = {
  adopted: { label: 'Adopted', variant: 'success' },
  rolling: { label: 'Rolling out', variant: 'processing' },
  superseded: { label: 'Superseded', variant: 'inactive' },
  low: { label: 'Low adoption', variant: 'warning' },
}

type AdoptionPoint = {
  label: string
  fullDate: string
  /** False where no one was active: the shares carry over from before. */
  measured: boolean
  older: number | null
  /** Active users per charted version, oldest first. */
  users: number[]
  [key: `v${number}`]: number | null
}

/**
 * The version first seen latest, strictly before this one, in the retained
 * history. Null when the order is unknown (an undated version could fall
 * anywhere), nothing came before, or several tie for the spot.
 */
function previousRelease(
  version: string,
  history: readonly AnalyticsRelease[],
): string | null {
  const seen = history.find((release) => release.value === version)?.firstSeen
  if (!seen || history.some((release) => !release.firstSeen)) return null
  const earlier = history.filter(
    (release) => release.firstSeen && release.firstSeen < seen,
  )
  const latest = earlier.reduce(
    (max, release) =>
      (release.firstSeen ?? '') > max ? (release.firstSeen ?? '') : max,
    '',
  )
  const group = earlier.filter((release) => release.firstSeen === latest)
  return group.length === 1 ? group[0].value : null
}

function versionFilter(version: string): AnalyticsFilter {
  return {
    attribute: VERSION_ATTRIBUTE,
    query: equalFilterEntry(VERSION_ATTRIBUTE, version).query,
  }
}

type ReleasesProps = {
  projectId: string
  propertyId: string
  range: AnalyticsRange
  interval: AnalyticsChartInterval
  /** The page's filters without the version filter, so every version shows. */
  filters: readonly AnalyticsFilter[]
  /** Versions with traffic in the range, oldest first. */
  releases: readonly AnalyticsRelease[]
  /** Versions since the property was created, oldest first: real first-seen dates and release order. */
  history: readonly AnalyticsRelease[]
  /** Active users in the range across versions; undefined when a filter rules the total out. */
  activeUsers: number | undefined
  isLoading: boolean
  /** The version filter; its row shows as selected. */
  filteredVersion: string | null
  /** Opens the Overview filtered to a version. */
  onOpenVersion: (version: string) => void
}

/**
 * The Releases tab: how the newest release is landing, each version's share
 * of daily active users, and every version newest first with its stage and
 * the ratios that got worse than the release before it.
 */
export function Releases({
  projectId,
  propertyId,
  range,
  interval,
  filters,
  releases,
  history,
  activeUsers,
  isLoading,
  filteredVersion,
  onOpenVersion,
}: ReleasesProps) {
  const t = useT()
  const [shown, setShown] = useState(PAGE_ROWS)

  // Without first-seen dates (an API older than them) there is no release
  // order: rows keep the API's ranking, and nothing has a stage or a
  // release before it.
  const order = history
    .filter((release) => release.firstSeen)
    .map((release) => release.value)
  const orderKnown =
    history.length > 0 && history.every((release) => release.firstSeen)
  const firstSeen = new Map(
    history.map((release) => [release.value, release.firstSeen]),
  )
  const byVersion = new Map(releases.map((release) => [release.value, release]))
  const rows =
    order.length > 0
      ? [...releases].sort(
          (a, b) => order.indexOf(b.value) - order.indexOf(a.value),
        )
      : [...releases]

  // ── Adoption: the newest versions' share of each bucket's active users ──
  const charted = rows
    .slice(0, CHARTED_VERSIONS)
    .map((release) => release.value)
    .reverse()
  const colors = VERSION_COLORS.slice(VERSION_COLORS.length - charted.length)
  // Daily charts start the day before the oldest charted version shipped (a
  // week at least), so an app that ships often sees its rollout, not a month
  // of "Older versions".
  const oldestCharted = orderKnown ? firstSeen.get(charted[0]) : null
  const adoptionRange = useMemo<AnalyticsRange>(() => {
    if (interval !== '1d' || !oldestCharted) return range
    const end = new Date(range.endAt)
    const start = latestOf([
      new Date(range.startAt),
      earliestOf([
        addDays(startOfDay(new Date(oldestCharted)), -1),
        addDays(startOfDay(end), 1 - ADOPTION_MIN_DAYS),
      ]),
    ])
    return start.getTime() > new Date(range.startAt).getTime()
      ? { startAt: start.toISOString(), endAt: range.endAt }
      : range
  }, [interval, oldestCharted, range])
  const zoomed = adoptionRange !== range
  const series = useQueries({
    queries: [null, ...charted].map((version) =>
      analyticsEventMetricsQueryOptions(
        projectId,
        rows.length > 0 ? propertyId : null,
        null,
        adoptionRange,
        interval,
        version ? [...filters, versionFilter(version)] : filters,
      ),
    ),
  })
  const adoptionLoading = series.some(
    (query) => query.data === undefined && !query.isError,
  )
  const adoptionError = series.find((query) => query.isError)?.error
  const totals = buildAnalyticsChartPoints(
    series[0]?.data?.points ?? [],
    adoptionRange,
    interval,
  )
  const perVersion = charted.map((_, index) =>
    buildAnalyticsChartPoints(
      series[index + 1]?.data?.points ?? [],
      adoptionRange,
      interval,
    ),
  )
  const adoption: AdoptionPoint[] = []
  // A bucket with no one active keeps the shares before it, so the bands
  // don't drop to nothing overnight.
  let shares: { older: number; versions: number[] } | null = null
  let lastMeasured: AdoptionPoint | undefined
  for (const [bucket, point] of totals.entries()) {
    const users = perVersion.map((points) => points[bucket]?.visitors ?? 0)
    const sum = users.reduce((total, count) => total + count, 0)
    // Someone on two versions in one bucket counts in both, so the versions
    // can add up to more than the bucket's active users.
    const base = Math.max(point.visitors, sum)
    if (base > 0) {
      shares = {
        older: ((base - sum) / base) * 100,
        versions: users.map((count) => (count / base) * 100),
      }
    }
    const entry: AdoptionPoint = {
      label: point.date,
      fullDate: point.fullDate,
      measured: base > 0,
      older: shares?.older ?? null,
      users,
    }
    for (const index of charted.keys()) {
      entry[`v${index}`] = shares?.versions[index] ?? null
    }
    adoption.push(entry)
    if (entry.measured) lastMeasured = entry
  }

  // ── The newest release ──
  const rangeShare = (release: AnalyticsRelease) =>
    activeUsers ? Math.min(100, (release.visitors / activeUsers) * 100) : null
  const newest = orderKnown ? rows[0] : undefined
  const newestShare = newest
    ? ((lastMeasured && !adoptionLoading
        ? lastMeasured[`v${charted.length - 1}`]
        : null) ?? rangeShare(newest))
    : null
  const newestSeen = newest ? firstSeen.get(newest.value) : null
  const newestPrevious = newest ? previousRelease(newest.value, history) : null
  const newestBefore = newestPrevious
    ? byVersion.get(newestPrevious)
    : undefined

  const stageOf = (release: AnalyticsRelease): Stage | null => {
    if (!orderKnown) return null
    if (release === newest) {
      return newestShare !== null && newestShare >= ADOPTED_SHARE
        ? 'adopted'
        : 'rolling'
    }
    const seen = firstSeen.get(release.value)
    const share = rangeShare(release)
    if (!seen || share === null || share >= LOW_ADOPTION_SHARE) {
      return 'superseded'
    }
    // Low only when it had its chance: first seen inside the range, and the
    // newest for days. One replaced the next morning was just superseded.
    const shipped = new Date(seen).getTime()
    const next = Math.min(
      ...history
        .map((other) => new Date(other.firstSeen ?? 0).getTime())
        .filter((time) => time > shipped),
      Math.min(Date.now(), new Date(range.endAt).getTime()),
    )
    return shipped >= new Date(range.startAt).getTime() &&
      next - shipped >= LOW_ADOPTION_MIN_DAYS * 86_400_000
      ? 'low'
      : 'superseded'
  }

  // Newest first, a page at a time; the filtered version stays in view.
  const visibleRows = rows.filter(
    (release, index) => index < shown || release.value === filteredVersion,
  )

  return (
    <div className="w-full">
      {/* Active filters, removable in place. Hidden when none. */}
      <AnalyticsFilterChips />

      {rows.length > 0 ? (
        <div className="border-b border-border px-4 pb-4 pt-4 sm:px-6">
          {newest && newestShare !== null ? (
            <div
              data-testid="release-summary"
              className="mb-5 flex flex-col gap-1 rounded-md border border-border bg-muted/30 px-3 py-2.5 sm:flex-row sm:items-center sm:justify-between sm:gap-4"
            >
              <p className="flex min-w-0 items-start gap-2 text-[13px] text-foreground">
                <Tag
                  className="mt-0.5 size-3.5 shrink-0 text-muted-foreground"
                  aria-hidden
                />
                <span className="min-w-0">
                  <ReleaseSummary
                    version={newest.value}
                    share={newestShare}
                    firstSeen={newestSeen}
                    rangeEnd={range.endAt}
                  />
                  {newestPrevious && newestBefore ? (
                    <RatioChange
                      current={newest}
                      before={newestBefore}
                      previous={newestPrevious}
                    />
                  ) : null}
                </span>
              </p>
              {newestSeen ? (
                <p className="shrink-0 ps-[22px] text-[12px] text-muted-foreground sm:ps-0">
                  {t('First seen')}{' '}
                  {formatLocalizedDate(new Date(newestSeen), 'MMM d, HH:mm')}
                </p>
              ) : null}
            </div>
          ) : null}

          <div className="mb-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
            <p className="text-[12px] text-muted-foreground">
              <span className="font-medium text-foreground">
                {t('Version adoption')}
              </span>{' '}
              ·{' '}
              {interval === '1h'
                ? t('share of hourly active users')
                : zoomed
                  ? t('share of daily active users since {date}').replace(
                      '{date}',
                      formatLocalizedDate(
                        new Date(adoptionRange.startAt),
                        'MMM d',
                      ),
                    )
                  : t('share of daily active users')}
            </p>
            <div
              className={cn(
                'flex flex-wrap items-center gap-x-3 gap-y-1',
                FORCE_LTR_CLASS,
              )}
            >
              <LegendItem
                color={OLDER_COLOR}
                opacity={OLDER_OPACITY * 2}
                label={t('Older versions')}
              />
              {charted.map((version, index) => (
                <LegendItem
                  key={version}
                  color={colors[index]}
                  label={version}
                  mono
                />
              ))}
            </div>
          </div>
          <div
            className={cn('relative', FORCE_LTR_CLASS)}
            style={{ height: ADOPTION_CHART_HEIGHT }}
          >
            {adoptionError ? (
              <BreakdownMessage>
                {adoptionError instanceof Error
                  ? adoptionError.message
                  : t('Could not load analytics data')}
              </BreakdownMessage>
            ) : adoptionLoading ? (
              <div className="absolute inset-0 animate-pulse rounded-md bg-muted/40" />
            ) : (
              <div
                className={cn(
                  'absolute inset-0',
                  USAGE_CHART_FADE_IN_CLASS_NAME,
                )}
                data-testid="version-adoption"
              >
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart
                    data={adoption}
                    margin={{ top: 4, right: 4, bottom: 0, left: 0 }}
                  >
                    <YAxis
                      domain={[0, 100]}
                      ticks={SHARE_TICKS}
                      tickFormatter={(value: number) => `${value}%`}
                      tickLine={false}
                      axisLine={false}
                      width={40}
                      tick={{
                        fontSize: 10,
                        fill: 'var(--muted-foreground)',
                      }}
                    />
                    <XAxis
                      dataKey="label"
                      tickLine={false}
                      axisLine={false}
                      interval="preserveStartEnd"
                      minTickGap={32}
                      tick={{
                        fontSize: 10,
                        fill: 'var(--muted-foreground)',
                      }}
                    />
                    <Tooltip
                      isAnimationActive={false}
                      cursor={{
                        stroke: 'var(--foreground)',
                        strokeOpacity: 0.3,
                      }}
                      content={({ active, payload }) => {
                        const point = payload?.[0]?.payload as
                          | AdoptionPoint
                          | undefined
                        if (!active || !point) return null
                        return (
                          <AdoptionTooltip
                            point={point}
                            versions={charted}
                            colors={colors}
                          />
                        )
                      }}
                    />
                    <Area
                      type="linear"
                      dataKey="older"
                      stackId="share"
                      stroke="none"
                      fill={OLDER_COLOR}
                      fillOpacity={OLDER_OPACITY}
                      isAnimationActive={false}
                      dot={false}
                      activeDot={false}
                    />
                    {charted.map((version, index) => (
                      <Area
                        key={version}
                        type="linear"
                        dataKey={`v${index}`}
                        stackId="share"
                        stroke="none"
                        fill={colors[index]}
                        fillOpacity={0.85}
                        isAnimationActive={false}
                        dot={false}
                        activeDot={false}
                      />
                    ))}
                    {/* Over the bands, which fill the plot and would hide it. */}
                    <CartesianGrid
                      strokeDasharray="3 3"
                      stroke="var(--border)"
                      vertical={false}
                    />
                  </AreaChart>
                </ResponsiveContainer>
              </div>
            )}
          </div>
        </div>
      ) : null}

      <div className="mx-auto w-full max-w-7xl px-4 py-6 sm:px-6">
        <div className="flex flex-col rounded-lg border border-border bg-card">
          <BreakdownHeader
            title="Releases"
            description="Newest first. Red cells are worse than the release before."
          />
          {rows.length === 0 ? (
            <div className="h-[240px] p-4">
              {isLoading ? (
                <BreakdownSkeleton rows={SKELETON_ROWS} />
              ) : (
                <BreakdownMessage>
                  {t('No events with an appVersion prop in this range')}
                </BreakdownMessage>
              )}
            </div>
          ) : (
            <>
              <div className="overflow-x-auto">
                <table className="w-full min-w-[760px] text-[13px]">
                  <thead>
                    <tr className="border-b border-border text-[11px] text-muted-foreground">
                      <th className="px-4 py-2 text-start font-medium">
                        {t('Version')}
                      </th>
                      <th className="px-4 py-2 text-start font-medium">
                        {t('Stage')}
                      </th>
                      <th className="px-4 py-2 text-end font-medium">
                        {t('Active users')}
                      </th>
                      <th className="px-4 py-2 text-end font-medium">
                        {t('Share of active users')}
                      </th>
                      <th className="px-4 py-2 text-end font-medium">
                        {t('Sessions')}
                      </th>
                      {RATIOS.map((ratio) => (
                        <th
                          key={ratio.label}
                          className="px-4 py-2 text-end font-medium"
                        >
                          {t(ratio.label)}
                        </th>
                      ))}
                      <th className="px-4 py-2 text-end font-medium">
                        {t('First seen')}
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {visibleRows.map((release) => {
                      const stage = stageOf(release)
                      const share = rangeShare(release)
                      const previous = previousRelease(release.value, history)
                      const before = previous
                        ? byVersion.get(previous)
                        : undefined
                      const seen =
                        firstSeen.get(release.value) ?? release.firstSeen
                      const selected = release.value === filteredVersion
                      return (
                        <tr
                          key={release.value}
                          tabIndex={0}
                          aria-selected={selected}
                          title={t('Show this version in Overview')}
                          onClick={() => onOpenVersion(release.value)}
                          onKeyDown={(event: KeyboardEvent) => {
                            if (event.key === 'Enter' || event.key === ' ') {
                              event.preventDefault()
                              onOpenVersion(release.value)
                            }
                          }}
                          className={cn(
                            'cursor-pointer border-b border-border tabular-nums transition-colors last:border-b-0 hover:bg-accent/50 focus-visible:bg-accent/50 focus-visible:outline-none',
                            selected && 'bg-accent hover:bg-accent',
                          )}
                        >
                          <td className="px-4 py-2.5 font-mono font-medium text-foreground">
                            {release.value}
                          </td>
                          <td className="px-4 py-2.5">
                            {stage ? (
                              <Badge variant={STAGES[stage].variant}>
                                {t(STAGES[stage].label)}
                              </Badge>
                            ) : (
                              <span className="text-muted-foreground">–</span>
                            )}
                          </td>
                          <td className="px-4 py-2.5 text-end text-foreground">
                            {formatNumber(release.visitors)}
                          </td>
                          <td className="px-4 py-2.5 text-end text-muted-foreground">
                            {share === null ? '–' : formatPercent(share)}
                          </td>
                          <td className="px-4 py-2.5 text-end text-foreground">
                            {formatNumber(release.sessions)}
                          </td>
                          {RATIOS.map((ratio) => {
                            const value = ratio.value(release)
                            const change = before
                              ? analyticsChangePercent(
                                  value,
                                  ratio.value(before),
                                )
                              : undefined
                            const worse =
                              value !== null &&
                              change !== undefined &&
                              change <= REGRESSION_PERCENT
                            return (
                              <td
                                key={ratio.label}
                                data-regression={worse || undefined}
                                title={
                                  before && previous
                                    ? `${previous}: ${formatRatio(ratio.value(before))}`
                                    : undefined
                                }
                                className={cn(
                                  'px-4 py-2.5 text-end',
                                  worse
                                    ? 'bg-red-500/10 text-red-600 dark:text-red-400'
                                    : 'text-foreground',
                                )}
                              >
                                {value === null ? '–' : formatRatio(value)}
                              </td>
                            )
                          })}
                          <td className="px-4 py-2.5 text-end text-muted-foreground">
                            {seen
                              ? formatLocalizedDate(
                                  new Date(seen),
                                  'MMM d, yyyy',
                                )
                              : '–'}
                          </td>
                        </tr>
                      )
                    })}
                  </tbody>
                </table>
              </div>
              {rows.length > PAGE_ROWS || !orderKnown ? (
                <div className="flex items-center justify-between gap-3 border-t border-border px-4 py-2">
                  <p className="text-[11px] text-muted-foreground">
                    {orderKnown
                      ? t('{shown} of {total} releases')
                          .replace('{shown}', String(visibleRows.length))
                          .replace('{total}', String(rows.length))
                      : t(
                          'Order unknown: some versions have no first-seen date',
                        )}
                  </p>
                  <div className="flex items-center gap-1">
                    {shown > PAGE_ROWS ? (
                      <Button
                        variant="ghost"
                        size="sm"
                        className="h-7 px-2 text-[12px] text-muted-foreground hover:text-foreground"
                        onClick={() => setShown(PAGE_ROWS)}
                      >
                        {t('Show less')}
                      </Button>
                    ) : null}
                    {shown < rows.length ? (
                      <Button
                        variant="outline"
                        size="sm"
                        className="h-7 px-2.5 text-[12px]"
                        onClick={() => setShown((count) => count + PAGE_ROWS)}
                      >
                        {t('Show more')}
                      </Button>
                    ) : null}
                  </div>
                </div>
              ) : null}
            </>
          )}
        </div>
      </div>
    </div>
  )
}

/** "0.25.3 reached 41% of active users in 26 hours." */
function ReleaseSummary({
  version,
  share,
  firstSeen,
  rangeEnd,
}: {
  version: string
  share: number
  firstSeen: string | null | undefined
  rangeEnd: string
}) {
  const t = useT()
  const shareText = `${Math.round(share)}%`
  if (!firstSeen) {
    return (
      <>
        {t('{version} is on {share} of active users.')
          .replace('{version}', version)
          .replace('{share}', shareText)}
      </>
    )
  }
  const end = Math.min(Date.now(), new Date(rangeEnd).getTime())
  const hours = Math.max(
    1,
    Math.round((end - new Date(firstSeen).getTime()) / 36e5),
  )
  const duration =
    hours < 48
      ? t('{count} hours').replace('{count}', String(hours))
      : t('{count} days').replace('{count}', String(Math.round(hours / 24)))
  return (
    <>
      {t('{version} reached {share} of active users in {duration}.')
        .replace('{version}', version)
        .replace('{share}', shareText)
        .replace('{duration}', duration)}
    </>
  )
}

/** The ratio that moved most against the release before, when it moved enough to matter. */
function RatioChange({
  current,
  before,
  previous,
}: {
  current: AnalyticsRelease
  before: AnalyticsRelease
  previous: string
}) {
  const t = useT()
  const moves = RATIOS.flatMap((ratio) => {
    const now = ratio.value(current)
    const then = ratio.value(before)
    const change = analyticsChangePercent(now, then)
    return now !== null && then !== null && change !== undefined
      ? [{ ratio, now, then, change }]
      : []
  })
    .filter((move) => Math.abs(move.change) >= Math.abs(REGRESSION_PERCENT))
    .sort((a, b) => Math.abs(b.change) - Math.abs(a.change))
  const move = moves[0]
  if (!move) return null
  return (
    <>
      {' '}
      {t('{metric} went from {before} to {after} compared with {version}.')
        .replace('{metric}', t(move.ratio.label))
        .replace('{before}', formatRatio(move.then))
        .replace('{after}', formatRatio(move.now))
        .replace('{version}', previous)}
    </>
  )
}

function LegendItem({
  color,
  label,
  opacity = 1,
  mono = false,
}: {
  color: string
  label: string
  opacity?: number
  mono?: boolean
}) {
  return (
    <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
      <span
        className="size-2 rounded-[2px]"
        style={{ backgroundColor: color, opacity }}
      />
      <span className={cn(mono && 'font-mono')}>{label}</span>
    </span>
  )
}

function AdoptionTooltip({
  point,
  versions,
  colors,
}: {
  point: AdoptionPoint
  versions: readonly string[]
  colors: readonly string[]
}) {
  const t = useT()
  const older = point.measured ? point.older : null
  return (
    <div className="min-w-[180px] rounded-md border border-border bg-popover px-3 py-2 text-[11px]">
      <p className="mb-1.5 text-muted-foreground">{point.fullDate}</p>
      {point.measured ? (
        <div className="space-y-1">
          {versions
            .map((version, index) => ({ version, index }))
            .reverse()
            .map(({ version, index }) => (
              <div
                key={version}
                className="flex items-center justify-between gap-4"
              >
                <span className="flex items-center gap-1.5 font-mono text-foreground">
                  <span
                    className="size-2 rounded-[2px]"
                    style={{ backgroundColor: colors[index] }}
                  />
                  {version}
                </span>
                <span className="tabular-nums text-foreground">
                  {formatPercent(point[`v${index}`] ?? 0)}
                  <span className="ms-1.5 text-muted-foreground">
                    {formatNumber(point.users[index])}
                  </span>
                </span>
              </div>
            ))}
          {older !== null && older > 0 ? (
            <div className="flex items-center justify-between gap-4">
              <span className="flex items-center gap-1.5 text-muted-foreground">
                <span
                  className="size-2 rounded-[2px]"
                  style={{
                    backgroundColor: OLDER_COLOR,
                    opacity: OLDER_OPACITY * 2,
                  }}
                />
                {t('Older versions')}
              </span>
              <span className="tabular-nums text-muted-foreground">
                {formatPercent(older)}
              </span>
            </div>
          ) : null}
        </div>
      ) : (
        <p className="text-muted-foreground">{t('No active users')}</p>
      )}
    </div>
  )
}
