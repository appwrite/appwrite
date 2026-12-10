import { describe, expect, test } from 'bun:test'
import { GSTIN_PATTERN } from '@/lib/billing/gstin'

describe('GSTIN_PATTERN', () => {
  test.each(['22AAAAA0000A1Z5', '27AAPFU0939F1ZV', '29ABCDE1234F2ZK'])(
    'accepts %s',
    (gstin) => {
      expect(GSTIN_PATTERN.test(gstin)).toBe(true)
    },
  )

  test.each([
    '',
    '22aaaaa0000a1z5',
    '22AAAAA0000A1Z',
    '22AAAAA0000A1Z55',
    '22AAAAA0000A0Z5',
    '22AAAAA0000A1Y5',
    'AAAAAAA0000A1Z5',
  ])('rejects %s', (gstin) => {
    expect(GSTIN_PATTERN.test(gstin)).toBe(false)
  })
})
