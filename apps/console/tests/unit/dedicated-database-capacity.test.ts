import { describe, expect, test } from 'bun:test'
import {
  dedicatedDatabaseCapacityBannerId,
  DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT,
  DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE,
  describeDedicatedDatabaseCapacitySignal,
  getDedicatedDatabaseCapacitySignals,
  getDedicatedDatabaseCapacityUpgrade,
  getDedicatedDatabaseCpuSamples,
  hasDedicatedDatabaseCapacityPlanUpgrade,
  isDedicatedDatabaseCpuSaturated,
} from '@/lib/databases/dedicated-database-capacity'
import { fillGaugeChartPointsGaps } from '@/lib/usage/usage-events-common'

const ONE_CORE = 1000
const TWO_CORES = 2000

function samples(
  busy: number,
  total: number,
  busyValue: number,
  idleValue = 10,
) {
  return Array.from({ length: total }, (_, index) =>
    index < busy ? busyValue : idleValue,
  )
}

describe('thresholds', () => {
  test('are the documented values', () => {
    expect(DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT).toBe(90)
    expect(DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE).toBe(0.2)
  })
})

describe('describeDedicatedDatabaseCapacitySignal', () => {
  test('fills the thresholds in from the constants', () => {
    expect(describeDedicatedDatabaseCapacitySignal('cpu', (text) => text)).toBe(
      'CPU was at 90% or more for at least 20% of the last 24 hours.',
    )
  })

  test('fills the thresholds into the translated text', () => {
    expect(
      describeDedicatedDatabaseCapacitySignal('cpu', () => '{share}/{busy}'),
    ).toBe('20/90')
  })
})

describe('isDedicatedDatabaseCpuSaturated', () => {
  test('fires when exactly a fifth of the samples are busy', () => {
    expect(isDedicatedDatabaseCpuSaturated(samples(5, 25, 90), ONE_CORE)).toBe(
      true,
    )
  })

  test('stays quiet just under a fifth of the samples', () => {
    expect(isDedicatedDatabaseCpuSaturated(samples(4, 25, 100), ONE_CORE)).toBe(
      false,
    )
  })

  test('counts a sample at exactly 90% and not one just under', () => {
    expect(isDedicatedDatabaseCpuSaturated(samples(1, 5, 90), ONE_CORE)).toBe(
      true,
    )
    expect(isDedicatedDatabaseCpuSaturated(samples(5, 5, 89), ONE_CORE)).toBe(
      false,
    )
  })

  test('scales per-core samples to the tier cores', () => {
    expect(
      isDedicatedDatabaseCpuSaturated(samples(25, 25, 100), TWO_CORES),
    ).toBe(false)
    expect(
      isDedicatedDatabaseCpuSaturated(samples(5, 25, 180), TWO_CORES),
    ).toBe(true)
    expect(
      isDedicatedDatabaseCpuSaturated(samples(5, 25, 179), TWO_CORES),
    ).toBe(false)
  })

  test('says nothing without samples or an allocation', () => {
    expect(isDedicatedDatabaseCpuSaturated([], ONE_CORE)).toBe(false)
    expect(isDedicatedDatabaseCpuSaturated(samples(5, 5, 100), 0)).toBe(false)
    expect(isDedicatedDatabaseCpuSaturated(samples(5, 5, 100), null)).toBe(
      false,
    )
  })
})

describe('getDedicatedDatabaseCapacitySignals', () => {
  test('reports nothing for a quiet database', () => {
    expect(
      getDedicatedDatabaseCapacitySignals({ cpu: samples(0, 24, 0) }, ONE_CORE),
    ).toEqual([])
  })

  test('reports a busy CPU', () => {
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: samples(24, 24, 95) },
        ONE_CORE,
      ),
    ).toEqual(['cpu'])
  })

  test('memory at 100% triggers nothing', () => {
    const memory = samples(24, 24, 100)
    expect(
      getDedicatedDatabaseCapacitySignals(
        // @ts-expect-error memory is not a capacity input
        { cpu: samples(0, 24, 0, 20), memory },
        ONE_CORE,
      ),
    ).toEqual([])
  })
})

describe('getDedicatedDatabaseCpuSamples', () => {
  const from = new Date(Date.UTC(2026, 11, 9, 0))
  const to = new Date(Date.UTC(2026, 11, 9, 23))

  function hourly(readings: Record<number, number>) {
    const merged = new Map(
      Object.entries(readings).map(([hour, value]) => [
        new Date(Date.UTC(2026, 11, 9, Number(hour))).toISOString(),
        value,
      ]),
    )
    return fillGaugeChartPointsGaps(merged, from, to, '1h')
  }

  function quietHours(first: number, last: number) {
    return Object.fromEntries(
      Array.from({ length: last - first + 1 }, (_, index) => [
        first + index,
        10,
      ]),
    )
  }

  test('ignores a first reading backfilled over the leading buckets', () => {
    const points = hourly({ 4: 95, ...quietHours(5, 23) })

    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: points.map((point) => point.total) },
        ONE_CORE,
      ),
    ).toEqual(['cpu'])
    expect(getDedicatedDatabaseCpuSamples(points)).toHaveLength(20)
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: getDedicatedDatabaseCpuSamples(points) },
        ONE_CORE,
      ),
    ).toEqual([])
  })

  test('ignores a reading carried forward across a gap', () => {
    const points = hourly({
      ...quietHours(0, 9),
      10: 95,
      ...quietHours(15, 23),
    })

    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: points.map((point) => point.total) },
        ONE_CORE,
      ),
    ).toEqual(['cpu'])
    expect(getDedicatedDatabaseCpuSamples(points)).toHaveLength(20)
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: getDedicatedDatabaseCpuSamples(points) },
        ONE_CORE,
      ),
    ).toEqual([])
  })

  test('keeps every sampled bucket', () => {
    const points = hourly({
      ...quietHours(0, 18),
      19: 95,
      20: 95,
      21: 95,
      22: 95,
      23: 95,
    })

    expect(getDedicatedDatabaseCpuSamples(points)).toHaveLength(24)
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: getDedicatedDatabaseCpuSamples(points) },
        ONE_CORE,
      ),
    ).toEqual(['cpu'])
  })
})

describe('hasDedicatedDatabaseCapacityPlanUpgrade', () => {
  const pro = { order: 1, selfService: true }
  const scale = { order: 2, selfService: true }
  const enterprise = { order: 3, selfService: false }

  test('finds a larger self-service plan', () => {
    expect(hasDedicatedDatabaseCapacityPlanUpgrade(pro, [pro, scale])).toBe(
      true,
    )
  })

  test('has nothing above the top self-service plan', () => {
    expect(
      hasDedicatedDatabaseCapacityPlanUpgrade(scale, [pro, scale, enterprise]),
    ).toBe(false)
  })

  test('has nothing for a plan the organization cannot change itself', () => {
    expect(
      hasDedicatedDatabaseCapacityPlanUpgrade(enterprise, [pro, scale]),
    ).toBe(false)
  })

  test('has nothing without a plan', () => {
    expect(hasDedicatedDatabaseCapacityPlanUpgrade(null, [pro, scale])).toBe(
      false,
    )
  })
})

describe('getDedicatedDatabaseCapacityUpgrade', () => {
  const specifications = [
    { slug: 's-1vcpu-1gb', enabled: true },
    { slug: 's-2vcpu-2gb', enabled: true },
    { slug: 's-2vcpu-4gb', enabled: false },
    { slug: 's-4vcpu-8gb', enabled: false },
  ]
  const pro = { order: 1 }
  const scale = { order: 2 }
  const plans = [pro, scale]

  test('sends a database with a larger tier on its plan to compute', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade({
        specifications,
        current: 's-1vcpu-1gb',
        plan: pro,
        plans,
      }),
    ).toBe('compute')
  })

  test('sends a database on the plan largest tier to the plan', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade({
        specifications,
        current: 's-2vcpu-2gb',
        plan: pro,
        plans,
      }),
    ).toBe('plan')
  })

  test('offers nothing on the top plan when larger tiers stay locked', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade({
        specifications,
        current: 's-2vcpu-2gb',
        plan: scale,
        plans,
      }),
    ).toBeNull()
  })

  test('offers nothing on the largest tier overall', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade({
        specifications: [{ slug: 's-1vcpu-1gb', enabled: true }],
        current: 's-1vcpu-1gb',
        plan: pro,
        plans,
      }),
    ).toBeNull()
  })

  test('falls back to compute for an unlisted tier', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade({
        specifications,
        current: 'custom',
        plan: pro,
        plans,
      }),
    ).toBe('compute')
  })
})

describe('dedicatedDatabaseCapacityBannerId', () => {
  test('is keyed by database and signals', () => {
    expect(dedicatedDatabaseCapacityBannerId('db1', ['cpu'])).toBe(
      'dedicated-db-capacity-db1-cpu',
    )
    expect(dedicatedDatabaseCapacityBannerId('db1', ['cpu'])).not.toBe(
      dedicatedDatabaseCapacityBannerId('db2', ['cpu']),
    )
  })
})
