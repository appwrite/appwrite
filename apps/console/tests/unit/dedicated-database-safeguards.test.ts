import { describe, expect, test } from 'bun:test'
import {
  dedicatedDatabaseSafeguardsBannerId,
  getDedicatedDatabaseSafeguardGaps,
  listUnprotectedDedicatedDatabases,
} from '@/lib/databases/dedicated-database-safeguards'

function database(
  overrides: Partial<{
    $id: string
    name: string
    status: string
    engine: string
    api: string
    replicas: number
    pitr: boolean
  }> = {},
) {
  return {
    $id: 'db1',
    name: 'orders',
    status: 'ready',
    engine: 'postgresql',
    api: '',
    replicas: 1,
    pitr: true,
    ...overrides,
  }
}

describe('getDedicatedDatabaseSafeguardGaps', () => {
  test('reports nothing for a protected database', () => {
    expect(getDedicatedDatabaseSafeguardGaps(database(), 1)).toEqual([])
  })

  test('reports every missing safeguard in banner order', () => {
    expect(
      getDedicatedDatabaseSafeguardGaps(
        database({ replicas: 0, pitr: false }),
        0,
      ),
    ).toEqual(['replicas', 'pitr', 'backups'])
  })

  test('treats missing replica and PITR fields as off', () => {
    expect(getDedicatedDatabaseSafeguardGaps({}, 2)).toEqual([
      'replicas',
      'pitr',
    ])
  })

  test('reports no backup gap while policies are unknown', () => {
    expect(getDedicatedDatabaseSafeguardGaps(database(), null)).toEqual([])
  })
})

describe('dedicatedDatabaseSafeguardsBannerId', () => {
  test('changes with the set of gaps', () => {
    expect(dedicatedDatabaseSafeguardsBannerId('db1', ['replicas'])).not.toBe(
      dedicatedDatabaseSafeguardsBannerId('db1', ['replicas', 'pitr']),
    )
  })
})

describe('listUnprotectedDedicatedDatabases', () => {
  test('keeps ready PostgreSQL and MySQL databases with no replicas or PITR', () => {
    const databases = [
      database({ $id: 'protected' }),
      database({ $id: 'no-replicas', replicas: 0 }),
      database({ $id: 'no-pitr', engine: 'mysql', pitr: false }),
      database({ $id: 'provisioning', status: 'provisioning', replicas: 0 }),
      database({ $id: 'product', api: 'tablesdb', replicas: 0 }),
      database({ $id: 'mongo', engine: 'mongodb', replicas: 0 }),
    ]

    expect(
      listUnprotectedDedicatedDatabases(databases).map((db) => db.$id),
    ).toEqual(['no-replicas', 'no-pitr'])
  })
})
