import { describe, expect, test } from 'bun:test'
import {
  functionEmailAddress,
  isFunctionEmailEnabled,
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
