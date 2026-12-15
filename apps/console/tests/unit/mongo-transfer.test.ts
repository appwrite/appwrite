import { afterEach, describe, expect, test } from 'bun:test'
import { parseCsvDocuments } from '../../src/lib/mongo/transfer'

afterEach(() => {
  // A regression must not leave the shared test process polluted.
  delete (Object.prototype as Record<string, unknown>).polluted
})

describe('parseCsvDocuments', () => {
  test('nests dot paths into objects', () => {
    expect(
      parseCsvDocuments('name,address.city,address.zip\nAda,London,N1', {
        inferTypes: false,
      }),
    ).toEqual([{ name: 'Ada', address: { city: 'London', zip: 'N1' } }])
  })

  test('keeps prototype names as fields of the document', () => {
    const [document] = parseCsvDocuments(
      '__proto__.polluted,constructor.prototype.polluted\nyes,yes',
      { inferTypes: false },
    )
    expect(({} as Record<string, unknown>).polluted).toBeUndefined()
    expect(Object.getPrototypeOf(document)).toBe(Object.prototype)
    expect(JSON.stringify(document)).toBe(
      '{"__proto__":{"polluted":"yes"},"constructor":{"prototype":{"polluted":"yes"}}}',
    )
  })
})
