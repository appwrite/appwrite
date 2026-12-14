import {
  addDays,
  addHours,
  isSameDay,
  parseISO,
  startOfDay,
  startOfHour,
} from 'date-fns'
import type { Models } from '@appwrite.io/console'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import type {
  AnalyticsChartInterval,
  AnalyticsRange,
} from '@/lib/react-query/hooks'

export type AnalyticsSeriesKey =
  | 'events'
  | 'visitors'
  | 'sessions'
  | 'pageviews'
  | 'users'

export type AnalyticsChartPoint = {
  /** Short axis label. */
  date: string
  /** Bucket start in local time (used by the shared axis and brush). */
  day: Date
  /** Long label for the tooltip. */
  fullDate: string
  events: number
  visitors: number
  sessions: number
  pageviews: number
  /** Identified users only; 0 when the property records none. */
  users: number
}

/**
 * Map an API bucket timestamp onto the local bucket grid.
 *
 * Daily buckets are keyed by their calendar date part so a `YYYY-MM-DDT00:00Z`
 * bucket never shifts a day for viewers west of UTC. Hourly buckets are real
 * instants and are floored to the local hour.
 */
function bucketKey(
  value: string | null | undefined,
  interval: AnalyticsChartInterval,
): number | null {
  if (!value) return null
  if (interval === '1d') {
    const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(value)
    if (!match) return null
    const [, year, month, day] = match
    const date = new Date(Number(year), Number(month) - 1, Number(day))
    return Number.isNaN(date.getTime()) ? null : date.getTime()
  }
  const parsed = parseISO(value)
  return Number.isNaN(parsed.getTime()) ? null : startOfHour(parsed).getTime()
}

function bucketStart(date: Date, interval: AnalyticsChartInterval): Date {
  return interval === '1d' ? startOfDay(date) : startOfHour(date)
}

function nextBucket(date: Date, interval: AnalyticsChartInterval): Date {
  return interval === '1d' ? addDays(date, 1) : addHours(date, 1)
}

/** Safety cap so a malformed range can never build an unbounded grid. */
const MAX_BUCKETS = 2000

/**
 * Zero-filled series spanning the whole range, one point per bucket, so the
 * chart always covers the selected window even when the API omits empty
 * buckets.
 */
export function buildAnalyticsChartPoints(
  metrics: readonly Models.AnalyticsMetric[],
  range: AnalyticsRange,
  interval: AnalyticsChartInterval,
): AnalyticsChartPoint[] {
  const from = new Date(range.startAt)
  const to = new Date(range.endAt)
  if (Number.isNaN(from.getTime()) || Number.isNaN(to.getTime())) return []

  const lookup = new Map<
    number,
    {
      events: number
      visitors: number
      sessions: number
      pageviews: number
      users: number
    }
  >()
  for (const metric of metrics) {
    const key = bucketKey(metric.date, interval)
    if (key == null) continue
    const current = lookup.get(key) ?? {
      events: 0,
      visitors: 0,
      sessions: 0,
      pageviews: 0,
      users: 0,
    }
    lookup.set(key, {
      events: current.events + (metric.events ?? 0),
      visitors: current.visitors + (metric.visitors ?? 0),
      sessions: current.sessions + (metric.sessions ?? 0),
      pageviews: current.pageviews + (metric.pageviews ?? 0),
      users: current.users + (metric.users ?? 0),
    })
  }

  const spansMultipleDays = !isSameDay(from, to)
  const points: AnalyticsChartPoint[] = []
  let cursor = bucketStart(from, interval)
  const end = bucketStart(to, interval).getTime()

  while (cursor.getTime() <= end && points.length < MAX_BUCKETS) {
    const values = lookup.get(cursor.getTime())
    points.push({
      date:
        interval === '1d'
          ? formatLocalizedDate(cursor, 'd MMM')
          : spansMultipleDays
            ? formatLocalizedDate(cursor, 'd MMM HH:mm')
            : formatLocalizedDate(cursor, 'HH:mm'),
      day: cursor,
      fullDate:
        interval === '1d'
          ? formatLocalizedDate(cursor, 'EEE, MMM d, yyyy')
          : formatLocalizedDate(cursor, 'MMM d, yyyy HH:mm'),
      events: values?.events ?? 0,
      visitors: values?.visitors ?? 0,
      sessions: values?.sessions ?? 0,
      pageviews: values?.pageviews ?? 0,
      users: values?.users ?? 0,
    })
    cursor = nextBucket(cursor, interval)
  }

  return points
}

/**
 * Group notes by the chart bucket their date falls in, keyed by bucket index,
 * so notes in one bucket share a marker. Notes outside the grid are dropped.
 */
export function groupAnnotationsByBucket<T extends { date: string }>(
  points: readonly AnalyticsChartPoint[],
  annotations: readonly T[],
  interval: AnalyticsChartInterval,
): Map<number, T[]> {
  const groups = new Map<number, T[]>()
  if (points.length === 0) return groups
  const first = points[0].day.getTime()
  // Calendar step, not elapsed time: a DST day is 23 or 25 hours long.
  const end = nextBucket(points[points.length - 1].day, interval).getTime()
  for (const annotation of annotations) {
    const time = new Date(annotation.date).getTime()
    if (Number.isNaN(time) || time < first || time >= end) continue
    let index = points.length - 1
    while (index > 0 && points[index].day.getTime() > time) index--
    groups.set(index, [...(groups.get(index) ?? []), annotation])
  }
  return groups
}

/**
 * Group instants by the bucket the API series counts them in: floored to the
 * UTC hour (the API's bucket) and then mapped through `bucketKey` like the
 * series, so neither a local day nor a half-hour zone moves them. Instants
 * before the range start or off the grid are dropped: the first bucket can
 * begin before the range does.
 */
export function groupByApiBucket<T extends { date: string }>(
  points: readonly AnalyticsChartPoint[],
  items: readonly T[],
  interval: AnalyticsChartInterval,
  startAt: string,
): Map<number, T[]> {
  const start = new Date(startAt).getTime()
  const indexes = new Map(
    points.map((point, index) => [point.day.getTime(), index]),
  )
  const groups = new Map<number, T[]>()
  for (const item of items) {
    const instant = item.date ? new Date(item.date) : null
    if (!instant || !(instant.getTime() >= start)) continue
    instant.setUTCMinutes(0, 0, 0)
    const key = bucketKey(instant.toISOString(), interval)
    const index = key == null ? undefined : indexes.get(key)
    if (index === undefined) continue
    groups.set(index, [...(groups.get(index) ?? []), item])
  }
  return groups
}

/**
 * Fold marker groups closer than `minBuckets` buckets into the first group of
 * their run, so markers on a narrow or crowded chart never overlap. Each
 * merged group keeps its items in bucket order.
 */
export function mergeNearbyBuckets<T>(
  groups: ReadonlyMap<number, readonly T[]>,
  minBuckets: number,
): Map<number, T[]> {
  const merged = new Map<number, T[]>()
  let anchor: number | null = null
  for (const index of [...groups.keys()].sort((a, b) => a - b)) {
    const items = groups.get(index) ?? []
    if (anchor !== null && index - anchor < minBuckets) {
      merged.get(anchor)?.push(...items)
    } else {
      anchor = index
      merged.set(index, [...items])
    }
  }
  return merged
}

/** A time window to read the flat aggregate for, anchored at a chart bucket. */
export type AnalyticsBucketWindow = {
  /** Index of the first chart bucket the window covers. */
  index: number
  /** Number of consecutive buckets in the window. */
  size: number
  range: AnalyticsRange
}

/**
 * Most windows one chart will read the flat aggregate for. Each window is one
 * API request, so long ranges group consecutive buckets instead of fanning
 * out to hundreds of requests (e.g. hourly over a week = 168 buckets).
 */
export const MAX_AGGREGATE_WINDOWS = 60

/**
 * Split a chart's bucket grid into at most `maxWindows` windows of equal
 * bucket count, clamped to the selected range. Used to plot metrics that only
 * exist on the flat aggregate (bounce rate, durations, views per visit).
 */
export function buildBucketWindows(
  points: readonly AnalyticsChartPoint[],
  range: AnalyticsRange,
  maxWindows: number = MAX_AGGREGATE_WINDOWS,
): AnalyticsBucketWindow[] {
  if (points.length === 0) return []
  const rangeStart = new Date(range.startAt).getTime()
  const rangeEnd = new Date(range.endAt).getTime()
  const size = Math.max(1, Math.ceil(points.length / maxWindows))
  const windows: AnalyticsBucketWindow[] = []
  for (let index = 0; index < points.length; index += size) {
    const nextIndex = index + size
    const start = Math.max(rangeStart, points[index].day.getTime())
    const end =
      nextIndex < points.length
        ? Math.min(rangeEnd, points[nextIndex].day.getTime() - 1)
        : rangeEnd
    if (end < start) continue
    windows.push({
      index,
      size: Math.min(size, points.length - index),
      range: {
        startAt: new Date(start).toISOString(),
        endAt: new Date(end).toISOString(),
      },
    })
  }
  return windows
}

export function sumAnalyticsSeries(
  points: readonly AnalyticsChartPoint[],
): Record<AnalyticsSeriesKey, number> {
  return points.reduce(
    (acc, point) => ({
      events: acc.events + point.events,
      visitors: acc.visitors + point.visitors,
      sessions: acc.sessions + point.sessions,
      pageviews: acc.pageviews + point.pageviews,
      users: acc.users + point.users,
    }),
    { events: 0, visitors: 0, sessions: 0, pageviews: 0, users: 0 },
  )
}

/** Percent change, rounded to one decimal; `undefined` when not comparable. */
export function analyticsChangePercent(
  current: number | null | undefined,
  previous: number | null | undefined,
): number | undefined {
  if (current == null || previous == null) return undefined
  if (!Number.isFinite(current) || !Number.isFinite(previous)) return undefined
  if (previous <= 0) return current > 0 ? 100 : 0
  return Number((((current - previous) / previous) * 100).toFixed(1))
}

/** A label to place on one row above a chart, over its anchor. */
export type LabelCandidate = {
  /** Anchor, in pixels. */
  x: number
  width: number
  /** Higher places first. */
  priority: number
}

/** How far a label moves per try when its centred spot is taken. */
const LABEL_SHIFT_STEP = 4
/** Room a label keeps around its own anchor, and around others when moved. */
const LABEL_ANCHOR_MARGIN = 3

/**
 * Place labels on one row without overlap, highest priority first. A label
 * sits centred on its anchor (nudged inside `[left, right]`); when that spot
 * is taken it may move sideways, as long as it still covers its own anchor
 * and no other, so a moved label can't be read as another's. Kept only when
 * it clears every label already placed by `gap`. Returns the start of each
 * placed label, keyed by candidate index; the rest go unlabelled.
 */
export function placeLabels(
  candidates: readonly LabelCandidate[],
  left: number,
  right: number,
  gap: number,
): Map<number, number> {
  const placed = new Map<number, number>()
  const order = [...candidates.keys()].sort(
    (a, b) => candidates[b].priority - candidates[a].priority || a - b,
  )
  const clearOfPlaced = (start: number, width: number) =>
    [...placed].every(([other, otherStart]) => {
      const otherEnd = otherStart + candidates[other].width
      return start >= otherEnd + gap || start + width + gap <= otherStart
    })
  const coversOnly = (index: number, start: number, end: number) =>
    candidates.every((candidate, other) =>
      other === index
        ? candidate.x >= start + LABEL_ANCHOR_MARGIN &&
          candidate.x <= end - LABEL_ANCHOR_MARGIN
        : candidate.x < start - LABEL_ANCHOR_MARGIN ||
          candidate.x > end + LABEL_ANCHOR_MARGIN,
    )
  for (const index of order) {
    const { x, width } = candidates[index]
    if (width > right - left) continue
    const centred = Math.min(Math.max(x - width / 2, left), right - width)
    const starts = [centred]
    for (
      let shift = LABEL_SHIFT_STEP;
      shift <= width / 2 - LABEL_ANCHOR_MARGIN;
      shift += LABEL_SHIFT_STEP
    ) {
      starts.push(centred - shift, centred + shift)
    }
    const start = starts.find(
      (start, tries) =>
        start >= left &&
        start + width <= right &&
        (tries === 0 || coversOnly(index, start, start + width)) &&
        clearOfPlaced(start, width),
    )
    if (start !== undefined) placed.set(index, start)
  }
  return placed
}
