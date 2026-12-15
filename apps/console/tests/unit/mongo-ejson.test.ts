import { describe, expect, test } from 'bun:test'
import {
  formatInline,
  formatShell,
  parseIsoDate,
  parseShell,
  ShellParseError,
  toCanonical,
} from '../../src/lib/mongo/ejson'

const date = (ms: number) => ({ $date: { $numberLong: String(ms) } })

describe('ISODate', () => {
  test('reads text without an offset as UTC, like mongosh', () => {
    // Exact epoch milliseconds, so the result cannot depend on the machine's time zone.
    expect(parseShell('ISODate("2024-01-10")')).toEqual(date(1704844800000))
    expect(parseShell('ISODate("2024-01-10T00:00:00")')).toEqual(
      date(1704844800000),
    )
    expect(parseShell("ISODate('2024-01-10T10:20')")).toEqual(
      date(1704882000000),
    )
    expect(parseShell("new ISODate('2024-01-10 10:20:30.5')")).toEqual(
      date(1704882030500),
    )
  })

  test('takes the compact forms of the grammar', () => {
    expect(parseShell('ISODate("20240110")')).toEqual(date(1704844800000))
    expect(parseShell('ISODate("20240110T102030Z")')).toEqual(
      date(1704882030000),
    )
    expect(parseIsoDate('2024-0110T1020')).toBe(1704882000000)
  })

  test('applies an offset when the text names one', () => {
    expect(parseIsoDate('2024-01-10T10:20:30Z')).toBe(1704882030000)
    expect(parseIsoDate('2024-01-10T10:20:30+02:00')).toBe(1704874830000)
    expect(parseIsoDate('2024-01-10T10:20:30-0530')).toBe(1704901830000)
    expect(parseIsoDate('2024-01-10T10:20:30+02')).toBe(1704874830000)
  })

  test('keeps milliseconds and drops finer digits, as JavaScript does', () => {
    expect(parseIsoDate('2024-01-10T10:20:30.123456Z')).toBe(1704882030123)
    expect(parseIsoDate('2024-01-10T10:20:30.1Z')).toBe(1704882030100)
  })

  test('keeps years before 100 as written', () => {
    expect(parseIsoDate('0050-01-01')).toBe(-60589296000000)
    expect(parseIsoDate('0000-01-01')).toBe(-62167219200000)
  })

  test('rejects text that is not ISO-8601', () => {
    for (const text of [
      'Jan 10 2024',
      '2024-1-10',
      '2024-01-10T',
      '2024-01-10T10:',
      '2024-01-10Z',
      '2024-13-01',
      '2024-01-10T25:00',
      '2024-01-10T10:20:30.Z',
      '2024-01-10T10:20:30+2',
      '2024-01-10t10:20',
    ]) {
      expect(parseIsoDate(text)).toBeNull()
    }
    expect(() => parseShell('ISODate("Jan 10 2024")')).toThrow(ShellParseError)
    expect(() => parseShell('ISODate("Jan 10 2024")')).toThrow(
      /not a valid ISODate/,
    )
    expect(() => parseShell('ISODate(1704844800000)')).toThrow(ShellParseError)
  })

  test('is now without an argument', () => {
    const before = Date.now()
    const value = parseShell('ISODate()') as { $date: { $numberLong: string } }
    const ms = Number(value.$date.$numberLong)
    expect(ms).toBeGreaterThanOrEqual(before)
    expect(ms).toBeLessThanOrEqual(Date.now())
  })
})

describe('Date', () => {
  test('new Date() reads text the way JavaScript does', () => {
    expect(parseShell('new Date("2024-01-10T00:00:00Z")')).toEqual(
      date(1704844800000),
    )
    expect(parseShell('new Date(1704844800000)')).toEqual(date(1704844800000))
  })

  test('Date() without new is the current time as text', () => {
    const value = parseShell('Date()')
    expect(typeof value).toBe('string')
    expect(Number.isNaN(Date.parse(value as string))).toBe(false)
    // JavaScript ignores the arguments of Date() called as a function.
    expect(typeof parseShell('Date("2024-01-10")')).toBe('string')
  })
})

describe('$date', () => {
  test('rejects text that is not a date instead of reading epoch 0', () => {
    expect(() => parseShell('{ $date: "not a date" }')).toThrow(ShellParseError)
    expect(() => parseShell('{ at: { "$date": "soon" } }')).toThrow(
      /Invalid date/,
    )
    expect(() => toCanonical({ $date: 'soon' })).toThrow(ShellParseError)
  })

  test('still reads relaxed Extended JSON dates', () => {
    expect(parseShell('{ "$date": "2024-01-10T00:00:00Z" }')).toEqual(
      date(1704844800000),
    )
  })
})

describe('number literals', () => {
  test('are typed like mongosh: Int32 when integral in range, else Double', () => {
    expect(parseShell('1')).toEqual({ $numberInt: '1' })
    expect(parseShell('1.0')).toEqual({ $numberInt: '1' })
    expect(parseShell('1e3')).toEqual({ $numberInt: '1000' })
    expect(parseShell('-2147483648')).toEqual({ $numberInt: '-2147483648' })
    expect(parseShell('0x10')).toEqual({ $numberInt: '16' })
    expect(parseShell('-0x10')).toEqual({ $numberInt: '-16' })
    expect(parseShell('1.5')).toEqual({ $numberDouble: '1.5' })
    expect(parseShell('2147483648')).toEqual({
      $numberDouble: '2147483648.0',
    })
    expect(parseShell('3000000000')).toEqual({
      $numberDouble: '3000000000.0',
    })
    expect(parseShell('-0')).toEqual({ $numberDouble: '-0.0' })
  })

  test('give Int64, Decimal128 and integral Double only through helpers', () => {
    expect(parseShell("Long('3000000000')")).toEqual({
      $numberLong: '3000000000',
    })
    expect(parseShell("Decimal128('0.1')")).toEqual({ $numberDecimal: '0.1' })
    expect(parseShell('Double(30)')).toEqual({ $numberDouble: '30.0' })
  })

  test('a document keeps its number types through format and parse', () => {
    const document = {
      int: { $numberInt: '30' },
      double: { $numberDouble: '30.0' },
      fraction: { $numberDouble: '30.5' },
      large: { $numberDouble: '3000000000.0' },
      long: { $numberLong: '30' },
      decimal: { $numberDecimal: '30' },
    }
    const text = formatShell(document)
    expect(text).toContain('double: Double(30)')
    expect(parseShell(text)).toEqual(document)
  })

  test('previews a whole-number Double briefly', () => {
    expect(formatInline({ $numberDouble: '30.0' })).toBe('30.0')
  })
})

describe('legacy binary', () => {
  test('reads { $binary, $type } as canonical binary', () => {
    expect(parseShell('{ "$binary": "AQI=", "$type": "00" }')).toEqual({
      $binary: { base64: 'AQI=', subType: '00' },
    })
    expect(toCanonical({ $binary: 'AQI=', $type: '80' })).toEqual({
      $binary: { base64: 'AQI=', subType: '80' },
    })
    expect(formatShell({ $binary: 'AQI=', $type: '80' })).toBe(
      "Binary.createFromBase64('AQI=', 128)",
    )
  })
})
