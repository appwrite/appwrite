import { afterEach, describe, expect, test } from 'bun:test'
import {
  documentsToCsv,
  documentsToJson,
  parseCsvDocuments,
  parseJsonDocuments,
} from '../../src/lib/mongo/transfer'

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

describe('CSV round trip', () => {
  test('takes off the quote that guards formula-like text', () => {
    const documents = [
      { a: '-5', b: '=SUM(A1)', c: "'kept", d: '+1', e: "'=quoted" },
    ]
    const csv = documentsToCsv(documents)
    expect(csv).toContain("'-5,'=SUM(A1),'kept,'+1,''=quoted")
    for (const inferTypes of [true, false]) {
      expect(parseCsvDocuments(csv, { inferTypes })).toEqual(documents)
    }
  })

  test('keeps a number a number', () => {
    const csv = documentsToCsv([{ n: { $numberInt: '-5' } }])
    expect(parseCsvDocuments(csv, { inferTypes: true })).toEqual([
      { n: { $numberInt: '-5' } },
    ])
  })

  test('keeps Decimal128 as Decimal128', () => {
    const documents = [{ price: { $numberDecimal: '0.1' } }]
    const csv = documentsToCsv(documents)
    expect(csv).toContain('"{""$numberDecimal"":""0.1""}"')
    expect(parseCsvDocuments(csv, { inferTypes: true })).toEqual(documents)
  })
})

describe('JSON round trip', () => {
  test('keeps Decimal128 in both JSON formats', () => {
    const documents = [{ price: { $numberDecimal: '0.1' } }]
    for (const format of ['ejson', 'json'] as const) {
      const text = documentsToJson(documents, format)
      expect(text).toContain('"$numberDecimal": "0.1"')
      expect(parseJsonDocuments(text)).toEqual(documents)
    }
  })

  test('reads legacy binary as canonical binary', () => {
    expect(
      parseJsonDocuments('{ "data": { "$binary": "AQI=", "$type": "00" } }'),
    ).toEqual([{ data: { $binary: { base64: 'AQI=', subType: '00' } } }])
  })
})
