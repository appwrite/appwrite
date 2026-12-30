import { describe, expect, test } from 'bun:test'
import {
  functionEmailAddress,
  isFunctionEmailAllowed,
  isFunctionEmailEnabled,
  isFunctionEmailRefused,
  suggestFunctionEmailLabel,
  type FunctionWithEmail,
} from '@/lib/function-email'

describe('isFunctionEmailEnabled', () => {
  test('is on only when emailEnabled is true', () => {
    expect(
      isFunctionEmailEnabled({ emailEnabled: true } as FunctionWithEmail),
    ).toBe(true)
    expect(
      isFunctionEmailEnabled({ emailEnabled: false } as FunctionWithEmail),
    ).toBe(false)
    expect(isFunctionEmailEnabled({} as FunctionWithEmail)).toBe(false)
    expect(isFunctionEmailEnabled(null)).toBe(false)
  })
})

describe('isFunctionEmailAllowed', () => {
  test('refuses plans that turn email triggers off', () => {
    expect(isFunctionEmailAllowed({ functionsAllowEmail: false }, true)).toBe(
      false,
    )
  })

  test('allows plans that turn email triggers on or predate the flag', () => {
    expect(isFunctionEmailAllowed({ functionsAllowEmail: true }, true)).toBe(
      true,
    )
    expect(isFunctionEmailAllowed({ $id: 'tier-0' }, true)).toBe(true)
  })

  test('refuses while the plan is still loading', () => {
    expect(isFunctionEmailAllowed(undefined, true)).toBe(false)
    expect(isFunctionEmailAllowed(null, true)).toBe(false)
  })

  test('refuses the fallback plan a failed request leaves on a billing console', () => {
    expect(isFunctionEmailAllowed({ $id: 'self-hosted' }, true)).toBe(false)
  })

  test('allows the self-hosted plan on a self-hosted console', () => {
    expect(isFunctionEmailAllowed({ $id: 'self-hosted' }, false)).toBe(true)
  })
})

describe('isFunctionEmailRefused', () => {
  test('is certain only when the plan turns email triggers off', () => {
    expect(isFunctionEmailRefused({ functionsAllowEmail: false })).toBe(true)
    expect(isFunctionEmailRefused({ functionsAllowEmail: true })).toBe(false)
    expect(isFunctionEmailRefused({ $id: 'self-hosted' })).toBe(false)
    expect(isFunctionEmailRefused(undefined)).toBe(false)
  })
})

describe('suggestFunctionEmailLabel', () => {
  test('turns the function name into a label with the random part', () => {
    expect(suggestFunctionEmailLabel('Order Mailer!', 'x7k2ab')).toBe(
      'order-mailer-x7k2ab',
    )
  })

  test('falls back to a generic base for a name without label characters', () => {
    expect(suggestFunctionEmailLabel('', 'x7k2ab')).toBe('mail-x7k2ab')
    expect(suggestFunctionEmailLabel(null, 'x7k2ab')).toBe('mail-x7k2ab')
    expect(suggestFunctionEmailLabel('--__--', 'x7k2ab')).toBe('mail-x7k2ab')
  })

  test('keeps the label within 63 characters and never ends a part with -', () => {
    const label = suggestFunctionEmailLabel(`${'a'.repeat(55)} b`, 'x7k2ab')
    expect(label.length).toBeLessThanOrEqual(63)
    expect(label).toBe(`${'a'.repeat(55)}-x7k2ab`)
  })

  test('adds a fresh random part by default', () => {
    const first = suggestFunctionEmailLabel('mailer')
    expect(first.startsWith('mailer-')).toBe(true)
    expect(first.length).toBe('mailer-'.length + 6)
    expect(first.slice('mailer-'.length)).toMatch(/^[a-z0-9]{6}$/)
  })
})

describe('functionEmailAddress', () => {
  test('shows the domain with the contact local part', () => {
    expect(functionEmailAddress('orders-x7k2ab.appwrite.email')).toBe(
      'contact@orders-x7k2ab.appwrite.email',
    )
  })
})
