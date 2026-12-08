import { afterEach, describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  buildAnalyticsChartPoints,
  groupAnnotationsByBucket,
  groupByApiBucket,
  mergeNearbyBuckets,
  placeLabels,
} from '@/components/pages/projects/$projectId/analytics/_components/chart-series'

// Built from local dates so the daily bucket grid does not shift by timezone.
const range = {
  startAt: new Date(2026, 9, 1).toISOString(),
  endAt: new Date(2026, 9, 3, 23, 59, 59).toISOString(),
}

function bucket(
  date: string,
  pageviews: number | null,
): Models.AnalyticsMetric {
  return { date, visitors: 1, sessions: 1, events: 7, pageviews }
}

describe('analytics chart series pageviews', () => {
  test('carries a bucket pageview count through', () => {
    const points = buildAnalyticsChartPoints(
      [bucket('2026-10-01', 12)],
      range,
      '1d',
    )
    expect(points[0].pageviews).toBe(12)
  })

  test('zero-fills the buckets the API omits', () => {
    const points = buildAnalyticsChartPoints(
      [bucket('2026-10-01', 12), bucket('2026-10-03', 5)],
      range,
      '1d',
    )
    expect(points.map((point) => point.pageviews)).toEqual([12, 0, 5])
  })

  test('reads a null count as zero', () => {
    const points = buildAnalyticsChartPoints(
      [bucket('2026-10-01', null)],
      range,
      '1d',
    )
    expect(points[0].pageviews).toBe(0)
  })
})

describe('analytics chart annotations', () => {
  const points = buildAnalyticsChartPoints([], range, '1d')
  const note = (id: string, date: Date) => ({
    $id: id,
    date: date.toISOString(),
  })

  test('places a note on the bucket its date falls in', () => {
    const groups = groupAnnotationsByBucket(
      points,
      [note('a', new Date(2026, 9, 2, 15, 30))],
      '1d',
    )
    expect([...groups.keys()]).toEqual([1])
  })

  test('shares one marker between notes in the same bucket', () => {
    const groups = groupAnnotationsByBucket(
      points,
      [note('a', new Date(2026, 9, 3, 1)), note('b', new Date(2026, 9, 3, 22))],
      '1d',
    )
    expect(groups.get(2)?.map((item) => item.$id)).toEqual(['a', 'b'])
  })

  test('drops notes outside the grid', () => {
    const groups = groupAnnotationsByBucket(
      points,
      [
        note('before', new Date(2026, 8, 30, 23)),
        note('after', new Date(2026, 9, 4, 0, 30)),
      ],
      '1d',
    )
    expect(groups.size).toBe(0)
  })

  test('ends a one-bucket grid at the bucket, not later', () => {
    const grid = buildAnalyticsChartPoints(
      [],
      {
        startAt: new Date(2026, 9, 1, 10).toISOString(),
        endAt: new Date(2026, 9, 1, 10, 59).toISOString(),
      },
      '1h',
    )
    const groups = groupAnnotationsByBucket(
      grid,
      [
        note('inside', new Date(2026, 9, 1, 10, 45)),
        note('later', new Date(2026, 11, 1)),
      ],
      '1h',
    )
    expect(grid).toHaveLength(1)
    expect(groups.get(0)?.map((item) => item.$id)).toEqual(['inside'])
  })
})

// Last: changing the zone mid-file would shift the local-date grids above.
describe('analytics chart annotations across DST', () => {
  const timeZone = process.env.TZ
  afterEach(() => {
    if (timeZone === undefined) delete process.env.TZ
    else process.env.TZ = timeZone
  })

  const note = (id: string, date: Date) => ({
    $id: id,
    date: date.toISOString(),
  })

  test('keeps the last hour of a day after a 23-hour DST day', () => {
    process.env.TZ = 'Europe/Berlin'
    const grid = buildAnalyticsChartPoints(
      [],
      {
        startAt: new Date(2026, 2, 29).toISOString(),
        endAt: new Date(2026, 2, 30, 23, 59, 59).toISOString(),
      },
      '1d',
    )
    const groups = groupAnnotationsByBucket(
      grid,
      [note('late', new Date(2026, 2, 30, 23, 30))],
      '1d',
    )
    expect([...groups.keys()]).toEqual([1])
  })
})

describe('release markers outside UTC', () => {
  const timeZone = process.env.TZ
  afterEach(() => {
    if (timeZone === undefined) delete process.env.TZ
    else process.env.TZ = timeZone
  })

  const release = (date: string) => ({ date, version: '1.2.0' })

  // The index the series puts a bucket's events on, to compare markers against.
  const seriesIndex = (
    rangeArg: { startAt: string; endAt: string },
    date: string,
    interval: '1h' | '1d',
  ) =>
    buildAnalyticsChartPoints([bucket(date, 1)], rangeArg, interval).findIndex(
      (point) => point.events > 0,
    )

  for (const zone of ['America/Los_Angeles', 'Asia/Tokyo', 'Asia/Kolkata']) {
    test(`puts a daily marker on its events' UTC day in ${zone}`, () => {
      process.env.TZ = zone
      const days = {
        startAt: new Date(2026, 11, 6).toISOString(),
        endAt: new Date(2026, 11, 8, 23, 59, 59).toISOString(),
      }
      const grid = buildAnalyticsChartPoints([], days, '1d')
      const groups = groupByApiBucket(
        grid,
        [release('2026-12-07T02:00:00.000+00:00')],
        '1d',
        days.startAt,
      )
      const expected = seriesIndex(days, '2026-12-07T00:00:00.000+00:00', '1d')
      expect(expected).toBe(1)
      expect([...groups.keys()]).toEqual([expected])
    })

    test(`keeps a marker on the first day of the grid in ${zone}`, () => {
      process.env.TZ = zone
      const days = {
        startAt: new Date(2026, 11, 6).toISOString(),
        endAt: new Date(2026, 11, 8, 23, 59, 59).toISOString(),
      }
      const grid = buildAnalyticsChartPoints([], days, '1d')
      const groups = groupByApiBucket(
        grid,
        [release('2026-12-06T23:30:00.000+00:00')],
        '1d',
        days.startAt,
      )
      expect([...groups.keys()]).toEqual([0])
    })

    test(`puts an hourly marker on its events' hour in ${zone}`, () => {
      process.env.TZ = zone
      const hours = {
        startAt: new Date('2026-12-07T00:00:00.000Z').toISOString(),
        endAt: new Date('2026-12-07T05:59:59.000Z').toISOString(),
      }
      const grid = buildAnalyticsChartPoints([], hours, '1h')
      const groups = groupByApiBucket(
        grid,
        [release('2026-12-07T02:40:00.000+00:00')],
        '1h',
        hours.startAt,
      )
      const expected = seriesIndex(hours, '2026-12-07T02:00:00.000+00:00', '1h')
      expect(expected).toBeGreaterThan(-1)
      expect([...groups.keys()]).toEqual([expected])
    })
  }

  test('drops a release without a first-seen date', () => {
    const grid = buildAnalyticsChartPoints([], range, '1d')
    expect(
      groupByApiBucket(grid, [release('')], '1d', range.startAt).size,
    ).toBe(0)
  })

  test('drops a release first seen before a range that starts mid-bucket', () => {
    process.env.TZ = 'UTC'
    const hours = {
      startAt: '2026-12-07T12:30:00.000Z',
      endAt: '2026-12-07T15:59:59.000Z',
    }
    const grid = buildAnalyticsChartPoints([], hours, '1h')
    const groups = groupByApiBucket(
      grid,
      [
        { date: '2026-12-07T12:05:00.000Z', version: '1.1.0' },
        { date: '2026-12-07T12:40:00.000Z', version: '1.2.0' },
      ],
      '1h',
      hours.startAt,
    )
    expect(groups.get(0)?.map((item) => item.version)).toEqual(['1.2.0'])
    expect(groups.size).toBe(1)
  })
})

describe('release lines on a crowded chart', () => {
  test('keeps lines that are far enough apart', () => {
    const groups = new Map([
      [0, ['0.1.0']],
      [3, ['0.2.0']],
    ])
    expect([...mergeNearbyBuckets(groups, 2)]).toEqual([
      [0, ['0.1.0']],
      [3, ['0.2.0']],
    ])
  })

  test('folds a run of close lines into its first, in bucket order', () => {
    const groups = new Map([
      [5, ['0.4.0']],
      [1, ['0.1.0']],
      [2, ['0.2.0', '0.2.1']],
      [3, ['0.3.0']],
    ])
    expect([...mergeNearbyBuckets(groups, 3)]).toEqual([
      [1, ['0.1.0', '0.2.0', '0.2.1', '0.3.0']],
      [5, ['0.4.0']],
    ])
  })

  test('measures a run from its first line, so it never chains on', () => {
    const groups = new Map([
      [0, ['0.1.0']],
      [1, ['0.2.0']],
      [2, ['0.3.0']],
      [3, ['0.4.0']],
    ])
    expect([...mergeNearbyBuckets(groups, 2).keys()]).toEqual([0, 2])
  })

  test('leaves the groups it was given untouched', () => {
    const first = ['0.1.0']
    mergeNearbyBuckets(
      new Map([
        [0, first],
        [1, ['0.2.0']],
      ]),
      4,
    )
    expect(first).toEqual(['0.1.0'])
  })
})

describe('release labels on one row', () => {
  test('places the higher priority first and drops a label it covers', () => {
    const placed = placeLabels(
      [
        { x: 50, width: 40, priority: 1 },
        { x: 70, width: 40, priority: 2 },
      ],
      0,
      200,
      6,
    )
    expect([...placed]).toEqual([[1, 50]])
  })

  test('moves a label aside when it still covers only its own line', () => {
    const placed = placeLabels(
      [
        { x: 100, width: 40, priority: 1 },
        { x: 140, width: 40, priority: 2 },
      ],
      0,
      200,
      6,
    )
    expect(placed.get(1)).toBe(120)
    expect(placed.get(0)).toBe(72)
  })

  test('never moves a label over another line', () => {
    const placed = placeLabels(
      [
        { x: 100, width: 40, priority: 1 },
        { x: 140, width: 40, priority: 2 },
        { x: 80, width: 10, priority: 0 },
      ],
      0,
      200,
      6,
    )
    expect([...placed].sort(([a], [b]) => a - b)).toEqual([
      [1, 120],
      [2, 75],
    ])
  })

  test('nudges a label inside the row at its edges', () => {
    const placed = placeLabels(
      [
        { x: 5, width: 40, priority: 1 },
        { x: 198, width: 40, priority: 1 },
      ],
      0,
      200,
      6,
    )
    expect([...placed]).toEqual([
      [0, 0],
      [1, 160],
    ])
  })

  test('skips a label wider than the row', () => {
    expect(
      placeLabels([{ x: 50, width: 120, priority: 1 }], 0, 100, 6).size,
    ).toBe(0)
  })
})
