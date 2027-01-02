/**
 * Uptime from what endpoint checks record. A check's alert opens when the
 * check starts failing and resolves when it passes again, so the time an
 * endpoint was down is the time its alerts were open. A check counts from the
 * moment it was created; the period before that is not measured.
 */

import { localizeDigits } from '@/lib/i18n/currency'
import { addDays } from 'date-fns'

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

/** A span of downtime, in epoch milliseconds. */
export interface Outage {
  start: number
  end: number
}

interface AlertSpan {
  $createdAt: string
  resolvedAt?: string | null
}

/** The SLA targets the tab offers, as ratios. */
export const UPTIME_TARGETS = [0.99, 0.995, 0.999, 0.9995, 0.9999] as const

export const DEFAULT_UPTIME_TARGET = 0.999

/** The offered target closest to `value`, so a hand-edited link still reads as one of them. */
export function uptimeTarget(value: number | undefined): number {
  if (value === undefined || !Number.isFinite(value)) {
    return DEFAULT_UPTIME_TARGET
  }
  // Links carry the target as a percentage (`99.9`); a ratio (`0.999`) is read too.
  const ratio = value > 1 ? value / 100 : value
  return UPTIME_TARGETS.reduce((best, target) =>
    Math.abs(target - ratio) < Math.abs(best - ratio) ? target : best,
  )
}

/** An alert as the outage it stood for; still open, it lasts until `now`. */
export function alertOutage(alert: AlertSpan, now: number): Outage {
  const start = Date.parse(alert.$createdAt)
  const end = alert.resolvedAt ? Date.parse(alert.resolvedAt) : now
  return { start, end: Math.max(start, end) }
}

/** Overlapping outages joined, so two alerts open at once count once. */
export function mergeOutages(outages: Outage[]): Outage[] {
  const sorted = [...outages]
    .filter((outage) => outage.end > outage.start)
    .sort((a, b) => a.start - b.start)
  const merged: Outage[] = []
  for (const outage of sorted) {
    const last = merged[merged.length - 1]
    if (last && outage.start <= last.end) {
      last.end = Math.max(last.end, outage.end)
    } else {
      merged.push({ ...outage })
    }
  }
  return merged
}

/** Milliseconds of `outages` inside `[from, to)`. `outages` must not overlap. */
export function downtimeWithin(
  outages: Outage[],
  from: number,
  to: number,
): number {
  let total = 0
  for (const { start, end } of outages) {
    total += Math.max(0, Math.min(end, to) - Math.max(start, from))
  }
  return total
}

/** One check's record over a period. */
export interface CheckUptime {
  /** When the check started counting in the period: its creation or the period's start. */
  since: number
  /** Milliseconds the check was watched in the period. */
  observed: number
  /** Milliseconds it was down in the period. */
  downtime: number
  /** Up share of `observed`, from 0 to 1; null before the check existed. */
  uptime: number | null
  /** Incidents open at any point in the period. */
  incidents: number
  /** Full length of each incident that ended in the period, in milliseconds. */
  recoveries: number[]
  /** Longest incident open in the period, full length, in milliseconds. */
  longest: number
  /** When its latest incident in the period ended; null when it had none. */
  lastRecovery: number | null
  /** An incident is still open. */
  ongoing: boolean
  /** The joined outages, for drawing. */
  outages: Outage[]
}

/**
 * What one check's alerts add up to between `from` and `to`. `createdAt` is
 * when the check was created; time before it is not measured.
 */
export function checkUptime(
  alerts: AlertSpan[],
  createdAt: number,
  from: number,
  to: number,
  now: number,
): CheckUptime {
  const end = Math.min(to, now)
  const since = Math.min(Math.max(from, createdAt), end)
  const observed = Math.max(0, end - since)
  const raw = alerts
    .map((alert) => ({ alert, outage: alertOutage(alert, now) }))
    .filter(({ outage }) => outage.end > since && outage.start < end)
  const outages = mergeOutages(raw.map(({ outage }) => outage))
  const downtime = downtimeWithin(outages, since, end)

  const recoveries: number[] = []
  let longest = 0
  let lastRecovery: number | null = null
  let ongoing = false
  for (const { alert, outage } of raw) {
    const length = outage.end - outage.start
    longest = Math.max(longest, length)
    if (!alert.resolvedAt) {
      ongoing = true
      continue
    }
    if (outage.end <= end) {
      recoveries.push(length)
      lastRecovery = Math.max(lastRecovery ?? 0, outage.end)
    }
  }

  return {
    since,
    observed,
    downtime,
    uptime: observed > 0 ? Math.max(0, 1 - downtime / observed) : null,
    incidents: raw.length,
    recoveries,
    longest,
    lastRecovery,
    ongoing,
    outages,
  }
}

/** Every check's record added up, each weighted by how long it was watched. */
export interface UptimeTotals {
  observed: number
  downtime: number
  uptime: number | null
  incidents: number
  /** Mean time to recover, in milliseconds; null when nothing recovered. */
  meanRecovery: number | null
  longest: number
  lastRecovery: number | null
  ongoing: boolean
}

export function uptimeTotals(checks: CheckUptime[]): UptimeTotals {
  const observed = checks.reduce((sum, check) => sum + check.observed, 0)
  const downtime = checks.reduce((sum, check) => sum + check.downtime, 0)
  const recoveries = checks.flatMap((check) => check.recoveries)
  const lastRecoveries = checks
    .map((check) => check.lastRecovery)
    .filter((value): value is number => value !== null)
  return {
    observed,
    downtime,
    uptime: observed > 0 ? Math.max(0, 1 - downtime / observed) : null,
    incidents: checks.reduce((sum, check) => sum + check.incidents, 0),
    meanRecovery:
      recoveries.length > 0
        ? recoveries.reduce((sum, value) => sum + value, 0) / recoveries.length
        : null,
    longest: Math.max(0, ...checks.map((check) => check.longest)),
    lastRecovery:
      lastRecoveries.length > 0 ? Math.max(...lastRecoveries) : null,
    ongoing: checks.some((check) => check.ongoing),
  }
}

/** Downtime the target allows over what was watched, and how much of it is spent. */
export interface ErrorBudget {
  /** Milliseconds of downtime the target allows. */
  allowed: number
  /** Milliseconds left; negative once the target is missed. */
  remaining: number
  /** Share spent, from 0; above 1 once the target is missed. */
  spent: number
}

export function errorBudget(
  target: number,
  observed: number,
  downtime: number,
): ErrorBudget {
  const allowed = Math.max(0, (1 - target) * observed)
  return {
    allowed,
    remaining: allowed - downtime,
    spent: allowed > 0 ? downtime / allowed : downtime > 0 ? Infinity : 0,
  }
}

/** Bar lengths the strip picks from, shortest first. */
const BUCKET_STEPS = [
  15 * MINUTE,
  30 * MINUTE,
  HOUR,
  2 * HOUR,
  3 * HOUR,
  4 * HOUR,
  6 * HOUR,
  8 * HOUR,
  12 * HOUR,
  DAY,
  2 * DAY,
  7 * DAY,
  14 * DAY,
  30 * DAY,
]

/** Bars the strip draws at most, so each stays wide enough to hover. */
export const MAX_BUCKETS = 90

/** The shortest bar length that fits the period in `MAX_BUCKETS` bars. */
export function bucketStep(from: number, to: number): number {
  const span = Math.max(0, to - from)
  return (
    BUCKET_STEPS.find((step) => Math.ceil(span / step) <= MAX_BUCKETS) ??
    BUCKET_STEPS[BUCKET_STEPS.length - 1]
  )
}

/** Where each bar starts, the period's end last. Whole days follow the calendar across DST. */
export function bucketEdges(from: number, to: number, step: number): number[] {
  const edges: number[] = []
  const days = step % DAY === 0 ? step / DAY : 0
  for (let index = 0; ; index++) {
    const edge = days
      ? addDays(new Date(from), index * days).getTime()
      : from + index * step
    if (edge >= to) break
    edges.push(edge)
  }
  edges.push(to)
  return edges
}

/** How a bar reads: not watched, up the whole time, down for a little of it, or down for much of it. */
export type BucketState = 'none' | 'up' | 'degraded' | 'down'

/** Share of a bar's watched time down from which it reads as down. */
export const DOWN_SHARE = 0.25

export interface UptimeBucket {
  start: number
  end: number
  /** Milliseconds watched, summed over the checks drawn. */
  observed: number
  /** Milliseconds down, summed over the checks drawn. */
  downtime: number
  /** Checks that were down at some point in the bar. */
  affected: number
  /** The worst check's down share, which colors the bar. */
  worst: number
  /** Milliseconds the check down longest in the bar was down. */
  longestDown: number
  state: BucketState
}

/**
 * The period cut into bars, each adding up every check's watched and down
 * time. A bar is colored by its worst check, as a status page does, so one
 * endpoint that was down all day is not watered down by the healthy ones.
 */
export function uptimeBuckets(
  checks: Pick<CheckUptime, 'since' | 'outages'>[],
  from: number,
  to: number,
  now: number,
  step = bucketStep(from, to),
): UptimeBucket[] {
  const edges = bucketEdges(from, to, step)
  const buckets: UptimeBucket[] = []
  for (let index = 0; index < edges.length - 1; index++) {
    const start = edges[index]
    const end = edges[index + 1]
    let observed = 0
    let downtime = 0
    let affected = 0
    let worst = 0
    let longestDown = 0
    for (const check of checks) {
      const watchedFrom = Math.max(start, check.since)
      const watchedTo = Math.min(end, now)
      const watched = Math.max(0, watchedTo - watchedFrom)
      if (watched === 0) continue
      const down = downtimeWithin(check.outages, watchedFrom, watchedTo)
      observed += watched
      downtime += down
      if (down > 0) affected++
      worst = Math.max(worst, down / watched)
      longestDown = Math.max(longestDown, down)
    }
    buckets.push({
      start,
      end,
      observed,
      downtime,
      affected,
      worst,
      longestDown,
      state:
        observed === 0
          ? 'none'
          : worst === 0
            ? 'up'
            : worst < DOWN_SHARE
              ? 'degraded'
              : 'down',
    })
  }
  return buckets
}

/**
 * `99.98%`: two decimals, three from 99.99% up. Rounded down, so a period is
 * never shown with a nine it did not earn; only a clean period reads `100%`.
 */
export function formatUptime(ratio: number): string {
  if (ratio >= 1) return '100%'
  const percent = Math.max(0, ratio) * 100
  const digits = percent >= 99.99 ? 3 : 2
  const factor = 10 ** digits
  // The small epsilon keeps 99.9 from flooring to 99.89 through float error.
  return `${localizeDigits((Math.floor(percent * factor + 1e-6) / factor).toFixed(digits))}%`
}

/** `99.9%`: a target as offered, without trailing zeros. */
export function formatTarget(target: number): string {
  return localizeDigits(`${parseFloat((target * 100).toFixed(2))}%`)
}

const DURATION_UNITS = [
  ['day', 86400],
  ['hour', 3600],
  ['minute', 60],
  ['second', 1],
] as const

/**
 * `0s`, `42s`, `4m 12s`, `3h`, `2d 4h` in English: the largest unit and the
 * one after it, which is left out when it is 0. Units are the locale's narrow
 * ones, so Hebrew and Japanese read in their own words and order.
 */
export function formatDowntime(milliseconds: number, locale = 'en'): string {
  const seconds = Math.max(0, Math.round(milliseconds / 1000))
  const amount = (value: number, unit: string) =>
    new Intl.NumberFormat(locale, {
      style: 'unit',
      unit,
      unitDisplay: 'narrow',
    }).format(value)
  const first = DURATION_UNITS.findIndex(([, length]) => seconds >= length)
  if (first === -1) return amount(0, 'second')
  const [unit, length] = DURATION_UNITS[first]
  const parts = [amount(Math.floor(seconds / length), unit)]
  const next = DURATION_UNITS[first + 1]
  if (next) {
    const rest = Math.floor((seconds % length) / next[1])
    if (rest > 0) parts.push(amount(rest, next[0]))
  }
  return parts.join(' ')
}
