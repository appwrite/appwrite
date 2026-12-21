// Row updates PATCH a merge: omitted keys keep the stored value. Sending the
// loaded row back, including `$updatedAt`, overwrites concurrent edits and
// rewinds the timestamp. Create still forwards the editor payload as-is.

import { describe, expect, test } from 'bun:test'
import {
  buildRowUpdatePayload,
  buildSparseRowUpdatePayload,
  payloadForRowSave,
  rowUpdateValuesEqual,
  stripSystemRowAttributes,
} from '@/lib/database-row-save'
import { groupEditsIntoUpdateOperations } from '@/lib/database-row-inline-edits'
import { DatabaseType } from '@/lib/databases/database-type'

describe('stripSystemRowAttributes', () => {
  test('drops every $-prefixed key and keeps user fields, including falsy ones', () => {
    expect(
      stripSystemRowAttributes({
        $id: 'r2',
        $createdAt: '2026-01-01T00:00:00.000Z',
        $updatedAt: '2026-01-01T00:00:00.000Z',
        $databaseId: 'db',
        $tableId: 't',
        $collectionId: 'c',
        $permissions: ['read("any")'],
        $sequence: 4,
        name: 'Ada',
        score: 0,
        active: false,
        note: '',
      }),
    ).toEqual({
      name: 'Ada',
      score: 0,
      active: false,
      note: '',
    })
  })
})

describe('rowUpdateValuesEqual', () => {
  test('treats 0, false, and empty string as distinct from null', () => {
    expect(rowUpdateValuesEqual(0, 0)).toBe(true)
    expect(rowUpdateValuesEqual(false, false)).toBe(true)
    expect(rowUpdateValuesEqual('', '')).toBe(true)
    expect(rowUpdateValuesEqual(0, null)).toBe(false)
    expect(rowUpdateValuesEqual(false, null)).toBe(false)
    expect(rowUpdateValuesEqual('', null)).toBe(false)
    expect(rowUpdateValuesEqual(null, '')).toBe(false)
    expect(rowUpdateValuesEqual(null, [])).toBe(false)
    expect(rowUpdateValuesEqual(null, 0)).toBe(false)
    expect(rowUpdateValuesEqual(null, false)).toBe(false)
    expect(rowUpdateValuesEqual(null, undefined)).toBe(true)
  })

  test('compares arrays, nested coordinates, vectors, and objects deeply', () => {
    expect(rowUpdateValuesEqual(['a', 'b'], ['a', 'b'])).toBe(true)
    expect(rowUpdateValuesEqual(['a', 'b'], ['b', 'a'])).toBe(false)
    expect(rowUpdateValuesEqual([0, false, ''], [0, false, ''])).toBe(true)
    expect(
      rowUpdateValuesEqual(
        [
          [0, 1],
          [2, 3],
        ],
        [
          [0, 1],
          [2, 3],
        ],
      ),
    ).toBe(true)
    expect(rowUpdateValuesEqual([0.1, 0.2, 0.3], [0.1, 0.2, 0.3])).toBe(true)
    expect(rowUpdateValuesEqual([0.1, 0.2, 0.3], [0.1, 0.2, 0.4])).toBe(false)
    expect(
      rowUpdateValuesEqual({ city: 'NYC', zip: 0 }, { zip: 0, city: 'NYC' }),
    ).toBe(true)
    expect(rowUpdateValuesEqual({ city: 'NYC' }, { city: 'LA' })).toBe(false)
  })

  test('matches a relationship id to the populated row loaded into the editor', () => {
    expect(
      rowUpdateValuesEqual('author_1', { $id: 'author_1', name: 'Ada' }),
    ).toBe(true)
    expect(
      rowUpdateValuesEqual(
        ['tag_1', 'tag_2'],
        [
          { $id: 'tag_1', label: 'a' },
          { $id: 'tag_2', label: 'b' },
        ],
      ),
    ).toBe(true)
    expect(rowUpdateValuesEqual('author_2', { $id: 'author_1' })).toBe(false)
    expect(rowUpdateValuesEqual([], [{ $id: 'tag_1' }])).toBe(false)
  })
})

describe('buildRowUpdatePayload', () => {
  const loaded = {
    $id: 'r2',
    $createdAt: '2026-12-17T21:52:45.000Z',
    $updatedAt: '2026-12-17T21:52:45.000Z',
    $permissions: ['read("any")'],
    name: 'before',
    score: 25,
    active: false,
    count: 0,
    note: '',
    tags: ['a'],
    meta: { city: 'NYC' },
    embedding: [0.1, 0.2],
    location: [10, 20],
    author: { $id: 'author_1', name: 'Ada' },
    labels: [{ $id: 'tag_1', label: 'news' }],
  }

  test('omits unchanged fields and strips $-prefixed system keys', () => {
    expect(
      buildRowUpdatePayload(
        {
          ...loaded,
          name: 'after',
        },
        loaded,
      ),
    ).toEqual({ name: 'after' })
  })

  test('includes cleared null, empty string, empty array, 0, and false', () => {
    expect(
      buildRowUpdatePayload(
        {
          name: null,
          note: '',
          tags: [],
          count: 0,
          active: false,
        },
        {
          name: 'before',
          note: 'hello',
          tags: ['a'],
          count: 5,
          active: true,
        },
      ),
    ).toEqual({
      name: null,
      note: '',
      tags: [],
      count: 0,
      active: false,
    })
  })

  test('includes changed arrays, objects, vectors, spatial coordinates, and relationships', () => {
    expect(
      buildRowUpdatePayload(
        {
          tags: ['a', 'b'],
          meta: { city: 'LA' },
          embedding: [0.1, 0.9],
          location: [11, 20],
          author: 'author_2',
          labels: ['tag_1', 'tag_2'],
        },
        loaded,
      ),
    ).toEqual({
      tags: ['a', 'b'],
      meta: { city: 'LA' },
      embedding: [0.1, 0.9],
      location: [11, 20],
      author: 'author_2',
      labels: ['tag_1', 'tag_2'],
    })
  })

  test('omits a relationship that still points at the loaded related rows', () => {
    expect(
      buildRowUpdatePayload(
        {
          author: 'author_1',
          labels: ['tag_1'],
        },
        loaded,
      ),
    ).toEqual({})
  })

  test('includes a cleared relationship', () => {
    expect(
      buildRowUpdatePayload(
        {
          author: null,
          labels: [],
        },
        loaded,
      ),
    ).toEqual({
      author: null,
      labels: [],
    })
  })

  test('includes an explicit null that replaces a stored blank string or array', () => {
    expect(
      buildRowUpdatePayload(
        {
          note: null,
          tags: null,
        },
        {
          note: '',
          tags: [],
        },
      ),
    ).toEqual({
      note: null,
      tags: null,
    })
  })

  test('returns an empty object when only permissions would change', () => {
    expect(
      buildRowUpdatePayload(
        {
          $permissions: ['read("users")'],
          name: 'before',
          score: 25,
        },
        loaded,
      ),
    ).toEqual({})
  })
})

describe('buildSparseRowUpdatePayload', () => {
  test('omits an untouched blank that save rewrote to null', () => {
    expect(
      buildSparseRowUpdatePayload({
        converted: { note: null, tags: null, name: 'Ada' },
        current: { note: '', tags: [], name: 'Ada' },
        initial: { note: '', tags: [], name: 'Ada' },
        original: { note: '', tags: [], name: 'Ada' },
      }),
    ).toEqual({})
  })

  test('keeps an explicit Null edit of a stored blank', () => {
    expect(
      buildSparseRowUpdatePayload({
        converted: { note: null, tags: null },
        current: { note: null, tags: null },
        initial: { note: '', tags: [] },
        original: { note: '', tags: [] },
      }),
    ).toEqual({ note: null, tags: null })
  })

  test('keeps a converted embedding even when the form value did not change', () => {
    expect(
      buildSparseRowUpdatePayload({
        converted: { embedding: [0.2, 0.4] },
        current: { embedding: [0.1, 0.2] },
        initial: { embedding: [0.1, 0.2] },
        original: { embedding: [0.1, 0.2] },
      }),
    ).toEqual({ embedding: [0.2, 0.4] })
  })
})

describe('payloadForRowSave', () => {
  test('create keeps explicit $id, $createdAt, and $updatedAt', () => {
    const submitted = {
      $id: 'custom',
      $createdAt: '2026-01-01T00:00:00.000Z',
      $updatedAt: '2026-01-01T00:00:00.000Z',
      name: 'Ada',
      score: 0,
    }
    expect(payloadForRowSave(true, submitted, null)).toEqual(submitted)
  })

  test('update diffs against the loaded row', () => {
    expect(
      payloadForRowSave(
        false,
        {
          $createdAt: '2026-12-17T21:52:45.000Z',
          $updatedAt: '2026-12-17T21:52:45.000Z',
          name: 'after',
          score: 25,
        },
        { name: 'before', score: 25 },
      ),
    ).toEqual({ name: 'after' })
  })
})

describe('groupEditsIntoUpdateOperations', () => {
  test('sends only edited user columns and drops system date keys', () => {
    expect(
      groupEditsIntoUpdateOperations(
        [
          {
            databaseId: 'db',
            tableId: 't',
            rowId: 'r2',
            columnKey: 'name',
            originalValue: 'before',
            value: 'after',
          },
          {
            databaseId: 'db',
            tableId: 't',
            rowId: 'r2',
            columnKey: '$updatedAt',
            originalValue: '2026-12-17T21:52:45.000Z',
            value: '2026-12-17T22:21:35.000Z',
          },
        ],
        DatabaseType.Tablesdb,
      ),
    ).toEqual([
      {
        action: 'update',
        databaseId: 'db',
        tableId: 't',
        rowId: 'r2',
        data: { name: 'after' },
      },
    ])
  })
})
