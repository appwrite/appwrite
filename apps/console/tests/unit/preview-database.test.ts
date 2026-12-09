import { describe, expect, test } from 'bun:test'
import {
  PREVIEW_DATABASE_OFF,
  PREVIEW_DATABASE_OFF_VALUE,
  fromPreviewDatabaseSelectValue,
  isPreviewDatabaseCandidate,
  listPreviewDatabaseOptions,
  previewDatabaseEngine,
  toPreviewDatabaseSelectValue,
} from '@/lib/databases/preview-database'

function database(
  overrides: Partial<{
    $id: string
    name: string
    api: string | null
    engine: string | null
  }> = {},
) {
  return {
    $id: 'orders',
    name: 'Orders',
    api: '',
    engine: 'postgresql',
    ...overrides,
  }
}

describe('previewDatabaseEngine', () => {
  test('normalises postgres and keeps mysql', () => {
    expect(previewDatabaseEngine({ engine: 'postgres' })).toBe('postgresql')
    expect(previewDatabaseEngine({ engine: 'PostgreSQL' })).toBe('postgresql')
    expect(previewDatabaseEngine({ engine: 'mysql' })).toBe('mysql')
  })

  test('has no engine for engines without branching', () => {
    expect(previewDatabaseEngine({ engine: 'mongodb' })).toBeNull()
    expect(previewDatabaseEngine({ engine: 'mariadb' })).toBeNull()
    expect(previewDatabaseEngine({ engine: '' })).toBeNull()
    expect(previewDatabaseEngine({ engine: null })).toBeNull()
  })
})

describe('isPreviewDatabaseCandidate', () => {
  test('accepts native postgres and mysql databases', () => {
    expect(isPreviewDatabaseCandidate(database())).toBe(true)
    expect(isPreviewDatabaseCandidate(database({ engine: 'mysql' }))).toBe(true)
    expect(
      isPreviewDatabaseCandidate(
        database({ api: 'postgresql', engine: 'postgresql' }),
      ),
    ).toBe(true)
    expect(isPreviewDatabaseCandidate(database({ api: null }))).toBe(true)
  })

  test('rejects product-owned dedicated databases', () => {
    for (const api of ['tablesdb', 'documentsdb', 'vectorsdb']) {
      expect(isPreviewDatabaseCandidate(database({ api }))).toBe(false)
    }
  })

  test('rejects native mongo databases', () => {
    expect(isPreviewDatabaseCandidate(database({ engine: 'mongodb' }))).toBe(
      false,
    )
  })
})

describe('listPreviewDatabaseOptions', () => {
  test('lists only native postgres and mysql databases, in order', () => {
    const options = listPreviewDatabaseOptions(
      [
        database({ $id: 'orders', name: 'Orders' }),
        database({ $id: 'documents', name: 'Docs', api: 'documentsdb' }),
        database({ $id: 'sessions', name: 'Sessions', engine: 'mongodb' }),
        database({ $id: 'shop', name: 'Shop', engine: 'mysql' }),
      ],
      PREVIEW_DATABASE_OFF,
    )

    expect(options).toEqual([
      { id: 'orders', name: 'Orders', engine: 'postgresql' },
      { id: 'shop', name: 'Shop', engine: 'mysql' },
    ])
  })

  test('names a database without a name by its id', () => {
    expect(
      listPreviewDatabaseOptions(
        [database({ name: '' })],
        PREVIEW_DATABASE_OFF,
      ),
    ).toEqual([{ id: 'orders', name: 'orders', engine: 'postgresql' }])
  })

  test('keeps a saved database that is no longer listed', () => {
    expect(listPreviewDatabaseOptions([database()], 'deleted')).toEqual([
      { id: 'orders', name: 'Orders', engine: 'postgresql' },
      { id: 'deleted', name: 'deleted', engine: null },
    ])
  })

  test('does not repeat a saved database that is listed', () => {
    expect(listPreviewDatabaseOptions([database()], 'orders')).toHaveLength(1)
  })

  test('is empty when the project has no candidates and nothing is saved', () => {
    expect(
      listPreviewDatabaseOptions(
        [database({ api: 'tablesdb' })],
        PREVIEW_DATABASE_OFF,
      ),
    ).toEqual([])
  })
})

describe('preview database select value', () => {
  test('maps off to a value no database id can take', () => {
    expect(toPreviewDatabaseSelectValue(PREVIEW_DATABASE_OFF)).toBe(
      PREVIEW_DATABASE_OFF_VALUE,
    )
    expect(fromPreviewDatabaseSelectValue(PREVIEW_DATABASE_OFF_VALUE)).toBe(
      PREVIEW_DATABASE_OFF,
    )
  })

  test('passes database ids through both ways', () => {
    expect(toPreviewDatabaseSelectValue('orders')).toBe('orders')
    expect(fromPreviewDatabaseSelectValue('orders')).toBe('orders')
  })
})
