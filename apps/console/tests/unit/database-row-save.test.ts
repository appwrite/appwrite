// The row save mutation branches on rowId alone: a non-null value is sent as
// an update (PATCH), which 404s for a row that does not exist yet. A custom ID
// typed into the create form therefore must never surface as rowId.

import { describe, expect, test } from 'bun:test'
import {
  dropLoneMinus,
  buildSparseRowUpdatePayload,
  payloadForRowSave,
  resolveRowSaveTarget,
} from '@/lib/database-row-save'

describe('resolveRowSaveTarget', () => {
  test('create without a custom ID leaves both IDs unset', () => {
    expect(
      resolveRowSaveTarget({ isCreateMode: true, customRowId: undefined }),
    ).toEqual({ rowId: null, customId: undefined })
    expect(
      resolveRowSaveTarget({ isCreateMode: true, customRowId: '' }),
    ).toEqual({ rowId: null, customId: undefined })
  })

  test('create with a custom ID keeps rowId null and forwards it as customId', () => {
    expect(
      resolveRowSaveTarget({ isCreateMode: true, customRowId: '123' }),
    ).toEqual({ rowId: null, customId: '123' })
  })

  test('create ignores any stale existing row ID', () => {
    expect(
      resolveRowSaveTarget({
        isCreateMode: true,
        existingRowId: 'stale',
        customRowId: '123',
      }),
    ).toEqual({ rowId: null, customId: '123' })
  })

  test('update targets the existing row and never sends a custom ID', () => {
    expect(
      resolveRowSaveTarget({
        isCreateMode: false,
        existingRowId: 'row_1',
        customRowId: 'ignored',
      }),
    ).toEqual({ rowId: 'row_1', customId: undefined })
  })

  test('update without a resolvable row ID falls back to null', () => {
    expect(
      resolveRowSaveTarget({ isCreateMode: false, existingRowId: undefined }),
    ).toEqual({ rowId: null, customId: undefined })
    expect(
      resolveRowSaveTarget({ isCreateMode: false, existingRowId: '' }),
    ).toEqual({ rowId: null, customId: undefined })
  })
})

describe('sparse row update payloads', () => {
  test('sends only changed fields and strips $-prefixed system keys', () => {
    expect(
      payloadForRowSave(
        false,
        {
          $id: 'r2',
          $createdAt: '2026-12-17T21:52:45.000Z',
          $updatedAt: '2026-12-17T21:52:45.000Z',
          $permissions: ['read("any")'],
          name: 'after',
          score: 25,
        },
        { name: 'before', score: 25 },
      ),
    ).toEqual({ name: 'after' })
  })

  test('keeps an explicit Null edit, including on a blank field', () => {
    expect(
      buildSparseRowUpdatePayload({
        converted: { note: null },
        current: { note: null },
        initial: { note: '' },
        original: { note: '' },
      }),
    ).toEqual({ note: null })
  })

  test('omits an untouched whitespace-only string rewritten to null', () => {
    expect(
      buildSparseRowUpdatePayload({
        converted: { note: null, name: 'Ada' },
        current: { note: '   ', name: 'Ada' },
        initial: { note: '   ', name: 'Ada' },
        original: { note: '   ', name: 'Ada' },
      }),
    ).toEqual({})
  })
})

describe('dropLoneMinus', () => {
  test('turns an unfinished minus into null', () => {
    expect(dropLoneMinus<unknown>('-')).toBeNull()
    expect(dropLoneMinus<unknown>(['-', '5'])).toEqual([null, '5'])
  })

  test('keeps real values', () => {
    expect(dropLoneMinus('-42')).toBe('-42')
  })
})
