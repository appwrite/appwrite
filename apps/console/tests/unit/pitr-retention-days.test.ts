import { describe, expect, test } from 'bun:test'
import { parsePitrRetentionDays } from '@/lib/databases/dedicated-pitr'

describe('parsePitrRetentionDays', () => {
  test('accepts whole days within the plan maximum', () => {
    expect(parsePitrRetentionDays('1', 35)).toBe(1)
    expect(parsePitrRetentionDays('14', 35)).toBe(14)
    expect(parsePitrRetentionDays('35', 35)).toBe(35)
  })

  test('trims surrounding whitespace', () => {
    expect(parsePitrRetentionDays('  7 ', 35)).toBe(7)
  })

  test('accepts leading zeros', () => {
    expect(parsePitrRetentionDays('007', 35)).toBe(7)
  })

  test('accepts any whole day when the plan has no maximum', () => {
    expect(parsePitrRetentionDays('365', null)).toBe(365)
  })

  test('rejects an empty or blank field', () => {
    expect(parsePitrRetentionDays('', 35)).toBeNull()
    expect(parsePitrRetentionDays('   ', 35)).toBeNull()
  })

  test('rejects zero', () => {
    expect(parsePitrRetentionDays('0', 35)).toBeNull()
    expect(parsePitrRetentionDays('00', null)).toBeNull()
  })

  test('rejects a value past the plan maximum', () => {
    expect(parsePitrRetentionDays('36', 35)).toBeNull()
  })

  test('rejects a leading sign', () => {
    expect(parsePitrRetentionDays('+7', 35)).toBeNull()
    expect(parsePitrRetentionDays('-7', 35)).toBeNull()
  })

  test('rejects decimals and exponents', () => {
    expect(parsePitrRetentionDays('7.5', 35)).toBeNull()
    expect(parsePitrRetentionDays('7.', 35)).toBeNull()
    expect(parsePitrRetentionDays('1e1', 35)).toBeNull()
  })

  test('rejects non-digit characters', () => {
    expect(parsePitrRetentionDays('seven', 35)).toBeNull()
    expect(parsePitrRetentionDays('7d', 35)).toBeNull()
    expect(parsePitrRetentionDays('1 4', 35)).toBeNull()
    expect(parsePitrRetentionDays('0x7', 35)).toBeNull()
  })

  test('rejects non-ASCII digits', () => {
    expect(parsePitrRetentionDays('٧', 35)).toBeNull()
    expect(parsePitrRetentionDays('７', 35)).toBeNull()
  })
})
