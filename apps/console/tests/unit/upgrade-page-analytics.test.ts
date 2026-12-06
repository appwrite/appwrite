import { describe, expect, test } from 'bun:test'
import { AppwriteException } from '@appwrite.io/console'
import { ANALYTICS_ACTIONS } from '@/lib/analytics-actions'
import {
  getDurationBucket,
  getLoadBucket,
  getUpgradeFailureReason,
  getUpgradePageEntry,
  getUpgradeVariant,
} from '@/lib/billing/upgrade-analytics'
import { getStripeErrorCode, StripePaymentError } from '@/lib/utils/stripe'

const NOW = 1_800_000_000_000

describe('upgrade page entry', () => {
  test('a tagged click in the last 30 seconds is the source and the start', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'smtp-upgrade', at: NOW - 2_000 },
      landedOnPage: false,
    })
    expect(entry).toEqual({ source: 'smtp-upgrade', startedAt: NOW - 2_000 })
  })

  test('an older click did not open the page', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'smtp-upgrade', at: NOW - 31_000 },
      landedOnPage: false,
    })
    expect(entry).toEqual({ source: 'untagged', startedAt: NOW })
  })

  test('a click on the page itself does not count: a reload is not a new entry', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'upgrade-select-pro', at: NOW - 1_000 },
      landedOnPage: true,
      documentStartedAt: NOW - 900,
    })
    expect(entry).toEqual({ source: 'external', startedAt: NOW - 900 })
  })

  test('loading the page from outside the Console is external, timed from the document', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: null,
      landedOnPage: true,
      documentStartedAt: NOW - 3_000,
    })
    expect(entry).toEqual({ source: 'external', startedAt: NOW - 3_000 })
  })
})

describe('buckets', () => {
  test.each([
    [0, '<1s'],
    [999, '<1s'],
    [1_000, '1-2s'],
    [3_999, '2-4s'],
    [7_999, '4-8s'],
    [8_000, '8s+'],
  ])('load %p ms is %p', (ms, bucket) => {
    expect(getLoadBucket(ms)).toBe(bucket)
  })

  test.each([
    [29_999, '<30s'],
    [30_000, '30s-2m'],
    [120_000, '2-5m'],
    [300_000, '5-15m'],
    [900_000, '15m+'],
  ])('duration %p ms is %p', (ms, bucket) => {
    expect(getDurationBucket(ms)).toBe(bucket)
  })
})

describe('failure reasons', () => {
  test('Stripe failures keep their cause and never the message', () => {
    const error = new StripePaymentError(
      'Your card ending 4242 was declined',
      'insufficient_funds',
    )
    expect(getUpgradeFailureReason(error)).toBe('insufficient_funds')
  })

  test('API failures use the error type, or the status without one', () => {
    expect(
      getUpgradeFailureReason(
        new AppwriteException('Nope', 400, 'billing_plan_region_not_eligible'),
      ),
    ).toBe('billing_plan_region_not_eligible')
    expect(getUpgradeFailureReason(new AppwriteException('Nope', 503))).toBe(
      'http_503',
    )
  })

  test('a failed fetch is a network failure; anything else is unknown', () => {
    expect(getUpgradeFailureReason(new TypeError('Failed to fetch'))).toBe(
      'network',
    )
    expect(getUpgradeFailureReason(new Error('boom'))).toBe('unknown')
    expect(getUpgradeFailureReason('boom')).toBe('unknown')
  })

  test('Stripe codes prefer the decline code, then the code, then the type', () => {
    expect(
      getStripeErrorCode({
        decline_code: 'insufficient_funds',
        code: 'card_declined',
        type: 'card_error',
      }),
    ).toBe('insufficient_funds')
    expect(
      getStripeErrorCode({ code: 'card_declined', type: 'card_error' }),
    ).toBe('card_declined')
    expect(getStripeErrorCode({ type: 'api_error' })).toBe('api_error')
    expect(getStripeErrorCode({})).toBe('unknown')
  })
})

describe('experiment variants', () => {
  const experiment = {
    id: 'annual-default',
    variants: ['control', 'annual'] as const,
  } as const

  test('with no experiment running everyone is control', () => {
    expect(getUpgradeVariant('user-1', undefined, null)).toBe('control')
  })

  test('an account keeps its variant, and accounts split about evenly', () => {
    const variants = Array.from({ length: 2_000 }, (_, index) =>
      getUpgradeVariant(`user-${index}`, experiment, null),
    )
    expect(getUpgradeVariant('user-7', experiment, null)).toBe(variants[7])
    const annual = variants.filter((variant) => variant === 'annual').length
    expect(annual).toBeGreaterThan(900)
    expect(annual).toBeLessThan(1_100)
  })

  test('a debug override wins only when it names a variant', () => {
    expect(getUpgradeVariant('user-1', experiment, 'annual')).toBe('annual')
    expect(getUpgradeVariant(undefined, experiment, 'annual')).toBe('annual')
    expect(getUpgradeVariant(undefined, experiment, 'bogus')).toBe('control')
  })
})

describe('upgrade page events', () => {
  const pageIds = Object.keys(ANALYTICS_ACTIONS).filter((id) =>
    id.startsWith('upgrade-page-'),
  )

  test('the lifecycle events exist', () => {
    expect(pageIds).toEqual([
      'upgrade-page-viewed',
      'upgrade-page-plan-selected',
      'upgrade-page-payment-added',
      'upgrade-page-payment-failed',
      'upgrade-page-coupon-applied',
      'upgrade-page-estimate-failed',
      'upgrade-page-submitted',
      'upgrade-page-authentication',
      'upgrade-page-completed',
      'upgrade-page-failed',
      'upgrade-page-left',
    ])
  })

  test('none is counted as an upgrade button by the reports', () => {
    for (const id of pageIds) {
      expect(id.endsWith('-upgrade')).toBe(false)
      expect(
        ANALYTICS_ACTIONS[id as keyof typeof ANALYTICS_ACTIONS],
      ).not.toEndWith(' Upgrade Clicked')
    }
  })
})
