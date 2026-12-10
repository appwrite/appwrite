import { describe, expect, test } from 'bun:test'
import { GSTIN_PATTERN, needsGstBillingDetails } from '@/lib/billing/gstin'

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

describe('needsGstBillingDetails', () => {
  test('no address: due only for visitors in India', () => {
    const none = { billingAddressId: null, address: undefined }
    expect(needsGstBillingDetails({ ...none, visitorCountry: 'IN' })).toBe(true)
    expect(needsGstBillingDetails({ ...none, visitorCountry: 'DE' })).toBe(
      false,
    )
    expect(needsGstBillingDetails({ ...none, visitorCountry: null })).toBe(
      false,
    )
  })

  test('an Indian address is due until it has a state', () => {
    const withAddress = (address: { country: string; state?: string }) =>
      needsGstBillingDetails({
        billingAddressId: 'address',
        address,
        visitorCountry: 'DE',
      })
    expect(withAddress({ country: 'IN' })).toBe(true)
    expect(withAddress({ country: 'IN', state: '' })).toBe(true)
    expect(withAddress({ country: 'IN', state: 'Karnataka' })).toBe(false)
  })

  test('an address outside India is never due, wherever the visitor is', () => {
    expect(
      needsGstBillingDetails({
        billingAddressId: 'address',
        address: { country: 'DE' },
        visitorCountry: 'IN',
      }),
    ).toBe(false)
  })

  // Another member's address cannot be read, so its country is unknown.
  test('an address that could not be loaded is not due', () => {
    expect(
      needsGstBillingDetails({
        billingAddressId: 'address',
        address: undefined,
        visitorCountry: 'IN',
      }),
    ).toBe(false)
  })
})
