import { describe, expect, test } from 'bun:test'
import {
  USAGE_GAUGE_BUCKET_TOO_LARGE_TYPE,
  USAGE_GAUGE_RANGE_TOO_LARGE_TYPE,
  resolveUsageChartErrorCopy,
  shouldSuppressUsageChartRetry,
} from '@/lib/usage/usage-history-errors'

const FALLBACK = {
  title: "Couldn't load usage",
  message: 'Try again.',
}

function resolve(error: unknown) {
  const copy = resolveUsageChartErrorCopy(error, 30, FALLBACK)
  return { copy, suppressRetry: shouldSuppressUsageChartRetry(copy) }
}

describe('resolveUsageChartErrorCopy', () => {
  test.each([
    [
      'a rate limit with its type',
      {
        code: 429,
        type: 'general_rate_limit_exceeded',
        message: 'Rate limit for the current endpoint has been exceeded.',
      },
    ],
    ['a bare 429', { code: 429 }],
  ])('keeps retry for %s', (_, error) => {
    const { copy, suppressRetry } = resolve(error)

    expect(copy.title).toBe('Too many usage requests')
    expect(copy.isRetentionLimit).toBe(false)
    expect(suppressRetry).toBe(false)
  })

  test.each([
    [USAGE_GAUGE_RANGE_TOO_LARGE_TYPE, 'Too much data for this interval'],
    [USAGE_GAUGE_BUCKET_TOO_LARGE_TYPE, 'Too many resources to chart'],
  ])('drops retry for %s', (type, title) => {
    const { copy, suppressRetry } = resolve({ type })

    expect(copy.title).toBe(title)
    expect(suppressRetry).toBe(true)
  })

  test('still reads a retention limit', () => {
    const { copy } = resolve({ code: 402, type: 'limit_history_exceeded' })

    expect(copy.isRetentionLimit).toBe(true)
  })

  test('still reads a missing addon', () => {
    const { copy } = resolve({ type: 'addon_not_found' })

    expect(copy.isAddonNotFound).toBe(true)
  })

  test('falls back for any other error', () => {
    const { copy, suppressRetry } = resolve(new Error('network down'))

    expect(copy.title).toBe(FALLBACK.title)
    expect(suppressRetry).toBe(false)
  })
})
