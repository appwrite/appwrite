import { describe, expect, test } from 'bun:test'
import {
  DEFAULT_UPTIME_TARGET,
  MAX_BUCKETS,
  bucketEdges,
  bucketStep,
  checkUptime,
  downtimeWithin,
  errorBudget,
  formatDowntime,
  formatTarget,
  formatUptime,
  mergeOutages,
  uptimeBuckets,
  uptimeTarget,
  uptimeTotals,
} from '@/lib/alerts/uptime'

const MINUTE = 60_000
const HOUR = 60 * MINUTE
const DAY = 24 * HOUR

/** Fixed origin, so every case reads the same instants. */
const T0 = Date.parse('2026-11-01T00:00:00.000Z')
const at = (offset: number) => new Date(T0 + offset).toISOString()

function alert(start: number, end: number | null) {
  return { $createdAt: at(start), resolvedAt: end === null ? null : at(end) }
}

describe('mergeOutages', () => {
  test('joins overlapping and touching outages and drops empty ones', () => {
    expect(
      mergeOutages([
        { start: 50, end: 60 },
        { start: 0, end: 10 },
        { start: 5, end: 20 },
        { start: 20, end: 30 },
        { start: 40, end: 40 },
      ]),
    ).toEqual([
      { start: 0, end: 30 },
      { start: 50, end: 60 },
    ])
  })

  test('counts downtime only inside the window', () => {
    const outages = [
      { start: 0, end: 10 },
      { start: 50, end: 60 },
    ]
    expect(downtimeWithin(outages, 5, 55)).toBe(10)
  })
})

describe('checkUptime', () => {
  test('a clean period is 100% up with no incidents', () => {
    const result = checkUptime([], T0 - DAY, T0, T0 + DAY, T0 + DAY)
    expect(result.uptime).toBe(1)
    expect(result.incidents).toBe(0)
    expect(result.lastRecovery).toBeNull()
    expect(result.ongoing).toBe(false)
  })

  test('counts only time after the check was created', () => {
    // Created halfway through the period, down for an hour.
    const result = checkUptime(
      [alert(18 * HOUR, 19 * HOUR)],
      T0 + 12 * HOUR,
      T0,
      T0 + DAY,
      T0 + DAY,
    )
    expect(result.observed).toBe(12 * HOUR)
    expect(result.downtime).toBe(HOUR)
    expect(result.uptime).toBeCloseTo(11 / 12, 10)
  })

  test('clips an incident that began before the period but keeps its full length', () => {
    const result = checkUptime(
      [alert(-HOUR, HOUR)],
      T0 - DAY,
      T0,
      T0 + DAY,
      T0 + DAY,
    )
    expect(result.downtime).toBe(HOUR)
    expect(result.incidents).toBe(1)
    expect(result.longest).toBe(2 * HOUR)
    expect(result.recoveries).toEqual([2 * HOUR])
    expect(result.lastRecovery).toBe(T0 + HOUR)
  })

  test('an open alert is down until now and leaves the recoveries out', () => {
    const result = checkUptime(
      [alert(2 * HOUR, 3 * HOUR), alert(20 * HOUR, null)],
      T0 - DAY,
      T0,
      T0 + DAY,
      T0 + 22 * HOUR,
    )
    expect(result.observed).toBe(22 * HOUR)
    expect(result.downtime).toBe(3 * HOUR)
    expect(result.ongoing).toBe(true)
    expect(result.recoveries).toEqual([HOUR])
  })

  test('two alerts open at once count their overlap once', () => {
    const result = checkUptime(
      [alert(HOUR, 3 * HOUR), alert(2 * HOUR, 4 * HOUR)],
      T0 - DAY,
      T0,
      T0 + DAY,
      T0 + DAY,
    )
    expect(result.downtime).toBe(3 * HOUR)
    expect(result.incidents).toBe(2)
  })

  test('ignores alerts outside the period', () => {
    const result = checkUptime(
      [alert(-3 * HOUR, -2 * HOUR), alert(2 * DAY, 2 * DAY + HOUR)],
      T0 - DAY,
      T0,
      T0 + DAY,
      T0 + 3 * DAY,
    )
    expect(result.incidents).toBe(0)
    expect(result.downtime).toBe(0)
  })

  test('a check created after the period has nothing to measure', () => {
    const result = checkUptime([], T0 + 2 * DAY, T0, T0 + DAY, T0 + 3 * DAY)
    expect(result.observed).toBe(0)
    expect(result.uptime).toBeNull()
  })
})

describe('uptimeTotals', () => {
  test('weights each check by how long it was watched', () => {
    const watchedAllDay = checkUptime(
      [alert(0, HOUR)],
      T0 - DAY,
      T0,
      T0 + DAY,
      T0 + DAY,
    )
    const watchedHalfDay = checkUptime(
      [],
      T0 + 12 * HOUR,
      T0,
      T0 + DAY,
      T0 + DAY,
    )
    const totals = uptimeTotals([watchedAllDay, watchedHalfDay])
    expect(totals.observed).toBe(36 * HOUR)
    expect(totals.downtime).toBe(HOUR)
    expect(totals.uptime).toBeCloseTo(35 / 36, 10)
    expect(totals.incidents).toBe(1)
    expect(totals.meanRecovery).toBe(HOUR)
    expect(totals.lastRecovery).toBe(T0 + HOUR)
  })

  test('has no uptime and no recovery time without data', () => {
    const totals = uptimeTotals([])
    expect(totals.uptime).toBeNull()
    expect(totals.meanRecovery).toBeNull()
    expect(totals.longest).toBe(0)
  })
})

describe('errorBudget', () => {
  test('99.9% of 30 days allows 43 m 12 s', () => {
    const budget = errorBudget(0.999, 30 * DAY, 10 * MINUTE)
    expect(budget.allowed).toBeCloseTo(43.2 * MINUTE, 3)
    expect(budget.remaining).toBeCloseTo(33.2 * MINUTE, 3)
    expect(budget.spent).toBeCloseTo(10 / 43.2, 6)
  })

  test('goes negative once the target is missed', () => {
    const budget = errorBudget(0.99, DAY, 30 * MINUTE)
    expect(budget.remaining).toBeLessThan(0)
    expect(budget.spent).toBeGreaterThan(1)
  })
})

describe('uptimeTarget', () => {
  test('reads percentages and ratios, snapping to an offered target', () => {
    expect(uptimeTarget(undefined)).toBe(DEFAULT_UPTIME_TARGET)
    expect(uptimeTarget(99.95)).toBe(0.9995)
    expect(uptimeTarget(0.99)).toBe(0.99)
    expect(uptimeTarget(42)).toBe(0.99)
    expect(uptimeTarget(Number.NaN)).toBe(DEFAULT_UPTIME_TARGET)
  })
})

describe('buckets', () => {
  test('picks a bar length that keeps the strip within its bar count', () => {
    // As dense as the strip allows: 30 days fill it with 8-hour bars.
    expect(bucketStep(T0, T0 + 30 * DAY)).toBe(8 * HOUR)
    expect(bucketStep(T0, T0 + 90 * DAY)).toBe(DAY)
    expect(bucketStep(T0, T0 + DAY)).toBe(30 * MINUTE)
    expect(bucketStep(T0, T0 + 7 * DAY)).toBe(2 * HOUR)
    expect(
      Math.ceil(365 * DAY) / bucketStep(T0, T0 + 365 * DAY),
    ).toBeLessThanOrEqual(MAX_BUCKETS)
  })

  test('edges end at the period end', () => {
    expect(bucketEdges(0, 10 * HOUR, 4 * HOUR)).toEqual([
      0,
      4 * HOUR,
      8 * HOUR,
      10 * HOUR,
    ])
  })

  test('colors each bar by its worst check and leaves unwatched bars empty', () => {
    const now = T0 + 3 * DAY + 12 * HOUR
    const healthy = checkUptime([], T0 - DAY, T0, T0 + 4 * DAY, now)
    const flaky = checkUptime(
      [alert(HOUR, 2 * HOUR), alert(DAY + HOUR, DAY + 20 * HOUR)],
      T0 - DAY,
      T0,
      T0 + 4 * DAY,
      now,
    )
    const buckets = uptimeBuckets([healthy, flaky], T0, T0 + 4 * DAY, now, DAY)
    expect(buckets.map((bucket) => bucket.state)).toEqual([
      'degraded',
      'down',
      'up',
      'up',
    ])
    expect(buckets[0].affected).toBe(1)
    expect(buckets[0].downtime).toBe(HOUR)
    expect(buckets[1].longestDown).toBe(19 * HOUR)
    // The last day is only half watched.
    expect(buckets[3].observed).toBe(2 * 12 * HOUR)

    const future = uptimeBuckets([healthy], T0, T0 + 2 * DAY, T0 + DAY, DAY)
    expect(future[1].state).toBe('none')
  })
})

describe('formatting', () => {
  test('uptime never rounds up into another nine', () => {
    expect(formatUptime(1)).toBe('100%')
    expect(formatUptime(0.99999)).toBe('99.999%')
    expect(formatUptime(0.999999)).toBe('99.999%')
    expect(formatUptime(0.9999)).toBe('99.990%')
    expect(formatUptime(0.999)).toBe('99.90%')
    expect(formatUptime(0.99876)).toBe('99.87%')
    expect(formatUptime(0.5)).toBe('50.00%')
  })

  test('targets drop trailing zeros', () => {
    expect(formatTarget(0.999)).toBe('99.9%')
    expect(formatTarget(0.9995)).toBe('99.95%')
    expect(formatTarget(0.99)).toBe('99%')
  })

  test('durations keep the two largest units', () => {
    expect(formatDowntime(0)).toBe('0s')
    expect(formatDowntime(42_000)).toBe('42s')
    expect(formatDowntime(4 * MINUTE + 12_000)).toBe('4m 12s')
    expect(formatDowntime(3 * HOUR + 20_000)).toBe('3h')
    expect(formatDowntime(2 * DAY + 5 * MINUTE)).toBe('2d')
    expect(formatDowntime(2 * DAY + 4 * HOUR)).toBe('2d 4h')
  })

  test('durations use the locale units', () => {
    // CLDR 45+ uses Latin narrow units (2h 31m) for ja on Linux ICU while older
    // macOS ICU uses 2時間 31分; assert against the runtime's own narrow ja units.
    const jaUnit = (value: number, unit: 'hour' | 'minute') =>
      new Intl.NumberFormat('ja', {
        style: 'unit',
        unit,
        unitDisplay: 'narrow',
      }).format(value)
    expect(formatDowntime(2 * HOUR + 31 * MINUTE, 'ja')).toBe(
      `${jaUnit(2, 'hour')} ${jaUnit(31, 'minute')}`,
    )
    expect(formatDowntime(13 * MINUTE, 'he')).toBe('13 דק׳')
  })
})
