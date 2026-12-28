import { describe, expect, test } from 'bun:test'
import { Query } from '@appwrite.io/console'
import { fitsConditionsBuilder } from '@/lib/firewall/conditions'

describe('fitsConditionsBuilder', () => {
  test('no conditions fit', () => {
    expect(fitsConditionsBuilder([])).toBe(true)
    expect(fitsConditionsBuilder(undefined)).toBe(true)
  })

  test('single-value conditions the builder writes fit', () => {
    expect(
      fitsConditionsBuilder([
        Query.startsWith('path', '/v1/account/sessions'),
        Query.equal('country', 'US'),
        Query.isNotNull('headers.x-forwarded-for'),
      ]),
    ).toBe(true)
  })

  test('the same conditions as objects fit', () => {
    expect(
      fitsConditionsBuilder([
        { method: 'equal', attribute: 'ip', values: ['10.0.0.1'] },
      ]),
    ).toBe(true)
  })

  test('several values in one condition do not fit', () => {
    expect(
      fitsConditionsBuilder([
        Query.equal('autonomousSystemNumber', ['13335', '16509', '14061']),
      ]),
    ).toBe(false)
  })

  test('and / or groups do not fit', () => {
    expect(
      fitsConditionsBuilder([
        Query.or([
          Query.equal('ip', '10.0.0.1'),
          Query.equal('ip', '10.0.0.2'),
        ]),
      ]),
    ).toBe(false)
    expect(
      fitsConditionsBuilder([Query.and([Query.equal('path', '/v1/health')])]),
    ).toBe(false)
  })

  test('an attribute the builder has no field for does not fit', () => {
    expect(fitsConditionsBuilder([Query.equal('unknownThing', 'x')])).toBe(
      false,
    )
  })

  test('a value the builder would rewrite does not fit', () => {
    // Country codes are saved uppercase.
    expect(fitsConditionsBuilder([Query.equal('country', 'us')])).toBe(false)
  })
})
