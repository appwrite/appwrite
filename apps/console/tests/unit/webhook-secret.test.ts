import { describe, expect, test } from 'bun:test'
import {
  isShortWebhookSecret,
  RECOMMENDED_WEBHOOK_SECRET_LENGTH,
} from '@/lib/utils/webhook-secret'

describe('isShortWebhookSecret', () => {
  test('does not warn when the secret is left empty to auto-generate', () => {
    expect(isShortWebhookSecret('')).toBe(false)
  })

  test('warns below the recommended length, including secrets the API accepts', () => {
    expect(isShortWebhookSecret('a')).toBe(true)
    expect(isShortWebhookSecret('password')).toBe(true)
    expect(
      isShortWebhookSecret('x'.repeat(RECOMMENDED_WEBHOOK_SECRET_LENGTH - 1)),
    ).toBe(true)
  })

  test('measures the secret as sent, without surrounding whitespace', () => {
    expect(isShortWebhookSecret('   ')).toBe(false)
    expect(
      isShortWebhookSecret(
        'x'.repeat(RECOMMENDED_WEBHOOK_SECRET_LENGTH - 1) + '   ',
      ),
    ).toBe(true)
    expect(
      isShortWebhookSecret(` ${'x'.repeat(RECOMMENDED_WEBHOOK_SECRET_LENGTH)} `),
    ).toBe(false)
  })

  test('does not warn at or above the recommended length', () => {
    expect(
      isShortWebhookSecret('x'.repeat(RECOMMENDED_WEBHOOK_SECRET_LENGTH)),
    ).toBe(false)
    expect(isShortWebhookSecret('f'.repeat(128))).toBe(false)
  })
})
