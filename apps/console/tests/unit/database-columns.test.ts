import { expect, test } from 'bun:test'
import { ColumnStatus, type Models } from '@appwrite.io/console'
import { rowsFilterColumnsFromAttributes } from '@/lib/table-filters/filter-configs/rows'
import { mapTableColumn } from '@/lib/utils/database-columns'

const column = {
  $createdAt: '2026-01-01T00:00:00.000Z',
  $updatedAt: '2026-01-01T00:00:00.000Z',
  key: 'state',
  description: '',
  required: false,
  status: ColumnStatus.Available,
  error: '',
}

test('builds enum filters from string columns with the SDK enum format', () => {
  const state: Models.ColumnEnum = {
    ...column,
    type: 'string',
    format: 'enum',
    elements: ['draft', 'published'],
  }

  const filters = rowsFilterColumnsFromAttributes([state])
  expect(filters.find((filter) => filter.id === 'state')).toMatchObject({
    type: 'enum',
    optional: true,
    elements: [
      { label: 'draft', value: 'draft' },
      { label: 'published', value: 'published' },
    ],
  })
})

test('preserves bigint bounds and zero defaults in the column editor', () => {
  const count: Models.ColumnBigint = {
    ...column,
    key: 'count',
    type: 'bigint',
    min: 0n,
    max: 9223372036854775807n,
    default: 0n,
  }

  expect(mapTableColumn(count)).toMatchObject({
    key: 'count',
    min: 0n,
    max: 9223372036854775807n,
    default: 0n,
  })
})
