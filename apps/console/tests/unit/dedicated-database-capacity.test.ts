import { describe, expect, test } from 'bun:test'
import {
  dedicatedDatabaseCapacityBannerId,
  DEDICATED_DB_CAPACITY_CONNECTION_LIMIT_SHARE,
  DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT,
  DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE,
  getDedicatedDatabaseCapacitySignals,
  getDedicatedDatabaseCapacityUpgrade,
  isDedicatedDatabaseCpuSaturated,
  isDedicatedDatabaseNearConnectionLimit,
} from '@/lib/databases/dedicated-database-capacity'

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
    expect(DEDICATED_DB_CAPACITY_CONNECTION_LIMIT_SHARE).toBe(0.8)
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

describe('isDedicatedDatabaseNearConnectionLimit', () => {
  test('fires when the peak reaches exactly 80% of the limit', () => {
    expect(isDedicatedDatabaseNearConnectionLimit([10, 80, 20], 100)).toBe(true)
  })

  test('stays quiet just under 80% of the limit', () => {
    expect(isDedicatedDatabaseNearConnectionLimit([10, 79, 20], 100)).toBe(
      false,
    )
  })

  test('says nothing without samples or a limit', () => {
    expect(isDedicatedDatabaseNearConnectionLimit([], 100)).toBe(false)
    expect(isDedicatedDatabaseNearConnectionLimit([99], null)).toBe(false)
    expect(isDedicatedDatabaseNearConnectionLimit([99], 0)).toBe(false)
  })
})

describe('getDedicatedDatabaseCapacitySignals', () => {
  const limits = { millicores: ONE_CORE, connectionLimit: 100 }

  test('reports nothing for a quiet database', () => {
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: samples(0, 24, 0), connections: [5, 6, 7] },
        limits,
      ),
    ).toEqual([])
  })

  test('memory at 100% triggers nothing', () => {
    const metrics = {
      cpu: samples(0, 24, 0, 20),
      connections: [5, 6, 7],
      memory: samples(24, 24, 100),
    }
    expect(getDedicatedDatabaseCapacitySignals(metrics, limits)).toEqual([])
  })

  test('reports both signals in banner order', () => {
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: samples(24, 24, 95), connections: [90] },
        limits,
      ),
    ).toEqual(['cpu', 'connections'])
  })

  test('drops the connections signal when the engine limit is unknown', () => {
    expect(
      getDedicatedDatabaseCapacitySignals(
        { cpu: samples(24, 24, 95), connections: [90] },
        { millicores: ONE_CORE, connectionLimit: null },
      ),
    ).toEqual(['cpu'])
  })
})

describe('getDedicatedDatabaseCapacityUpgrade', () => {
  const specifications = [
    { slug: 's-1vcpu-1gb', enabled: true },
    { slug: 's-2vcpu-2gb', enabled: true },
    { slug: 's-2vcpu-4gb', enabled: false },
    { slug: 's-4vcpu-8gb', enabled: false },
  ]

  test('sends a database with a larger tier on its plan to compute', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade(specifications, 's-1vcpu-1gb'),
    ).toBe('compute')
  })

  test('sends a database on the plan largest tier to the plan', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade(specifications, 's-2vcpu-2gb'),
    ).toBe('plan')
  })

  test('sends the largest tier overall to the plan', () => {
    expect(
      getDedicatedDatabaseCapacityUpgrade(
        [{ slug: 's-1vcpu-1gb', enabled: true }],
        's-1vcpu-1gb',
      ),
    ).toBe('plan')
  })

  test('falls back to compute for an unlisted tier', () => {
    expect(getDedicatedDatabaseCapacityUpgrade(specifications, 'custom')).toBe(
      'compute',
    )
  })
})

describe('dedicatedDatabaseCapacityBannerId', () => {
  test('is keyed by database and signals', () => {
    expect(
      dedicatedDatabaseCapacityBannerId('db1', ['cpu', 'connections']),
    ).toBe('dedicated-db-capacity-db1-cpu.connections')
    expect(dedicatedDatabaseCapacityBannerId('db1', ['cpu'])).not.toBe(
      dedicatedDatabaseCapacityBannerId('db1', ['connections']),
    )
  })
})
