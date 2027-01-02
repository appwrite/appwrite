import { describe, expect, test } from 'bun:test'
import {
  formatBinaryBytes,
  formatDecimalBytes,
} from '@/lib/utils/byte-display-unit'

describe('formatDecimalBytes', () => {
  test.each([
    [0, '0 B'],
    [999, '999 B'],
    [1_000, '1 KB'],
    [1_500, '1.5 KB'],
    [1_000_000, '1 MB'],
  ])('formats %p as %p', (bytes, expected) => {
    expect(formatDecimalBytes(bytes)).toBe(expected)
  })

  test.each([
    [999.6, '1 KB'],
    [999_949, '999.95 KB'],
    [999_999, '1 MB'],
    [999_999_999, '1 GB'],
    [999_999_999_999, '1 TB'],
  ])('promotes %p across the unit boundary as %p', (bytes, expected) => {
    expect(formatDecimalBytes(bytes)).toBe(expected)
  })

  test('formats bigint byte counts', () => {
    expect(formatDecimalBytes(999_999n)).toBe('1 MB')
  })
})

describe('formatBinaryBytes', () => {
  test.each([
    [0, '0 B'],
    [1023, '1023 B'],
    [1024, '1 KB'],
    [1_048_576, '1 MB'],
  ])('formats %p as %p', (bytes, expected) => {
    expect(formatBinaryBytes(bytes)).toBe(expected)
  })

  test.each([
    [1_048_575, '1 MB'],
    [1_073_741_823, '1 GB'],
  ])('promotes %p across the unit boundary as %p', (bytes, expected) => {
    expect(formatBinaryBytes(bytes)).toBe(expected)
  })

  test('does not promote a value that stays below the boundary', () => {
    expect(formatBinaryBytes(1_044_480)).toBe('1020 KB')
  })
})
