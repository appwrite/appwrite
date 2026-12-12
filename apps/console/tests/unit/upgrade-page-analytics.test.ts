import { describe, expect, test } from 'bun:test'
import { AppwriteException } from '@appwrite.io/console'
import { ANALYTICS_ACTIONS } from '@/lib/analytics-actions'
import { UPGRADE_ENTRY_TEST } from '@/lib/ab-tests'
import {
  getAnalyticsReferrerRoute,
  getAnalyticsRouteTemplate,
  noteAnalyticsRoute,
} from '@/lib/analytics'
import {
  UPGRADE_EXPERIMENT,
  getDurationBucket,
  getLoadBucket,
  getUpgradeEntryPoints,
  getUpgradeFailureReason,
  getUpgradePageEntry,
} from '@/lib/billing/upgrade-analytics'
import { getStripeErrorCode, StripePaymentError } from '@/lib/utils/stripe'

const NOW = 1_800_000_000_000

describe('upgrade page entry', () => {
  const from = '/organizations/$orgId/settings/billing'

  test('a tagged click in the last 2 minutes is the source and the start', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'smtp-upgrade', at: NOW - 45_000 },
      landedOnPage: false,
      from,
    })
    expect(entry).toEqual({
      source: 'smtp-upgrade',
      from,
      startedAt: NOW - 45_000,
    })
  })

  test('an older click did not open the page', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'smtp-upgrade', at: NOW - 121_000 },
      landedOnPage: false,
      from,
    })
    expect(entry).toEqual({ source: 'untagged', from, startedAt: NOW })
  })

  test('a later click on an untagged control takes the credit from an older tagged one', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'untagged', at: NOW - 1_000 },
      landedOnPage: false,
      from,
    })
    expect(entry).toEqual({ source: 'untagged', from, startedAt: NOW - 1_000 })
  })

  test('back or forward into the page is history', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'history', at: NOW - 500 },
      landedOnPage: false,
      from,
    })
    expect(entry).toEqual({ source: 'history', from, startedAt: NOW - 500 })
  })

  test('a click on the page itself does not count: a reload is not a new entry', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'upgrade-select-pro', at: NOW - 1_000 },
      landedOnPage: true,
      documentStartedAt: NOW - 900,
      from: 'none',
    })
    expect(entry).toEqual({
      source: 'external',
      from: 'none',
      startedAt: NOW - 900,
    })
  })

  test('a loaded page counts only a tagged click: anything else is external', () => {
    for (const action of ['untagged', 'history']) {
      const entry = getUpgradePageEntry({
        now: NOW,
        recent: { action, at: NOW - 1_000 },
        landedOnPage: true,
        documentStartedAt: NOW - 900,
        from: 'none',
      })
      expect(entry.source).toBe('external')
    }
    const tagged = getUpgradePageEntry({
      now: NOW,
      recent: { action: 'header-upgrade', at: NOW - 1_000 },
      landedOnPage: true,
      documentStartedAt: NOW - 900,
      from: 'none',
    })
    expect(tagged).toEqual({
      source: 'header-upgrade',
      from: 'none',
      startedAt: NOW - 1_000,
    })
  })

  test('loading the page from outside the Console is external, timed from the document', () => {
    const entry = getUpgradePageEntry({
      now: NOW,
      recent: null,
      landedOnPage: true,
      documentStartedAt: NOW - 3_000,
      from: 'none',
    })
    expect(entry).toEqual({
      source: 'external',
      from: 'none',
      startedAt: NOW - 3_000,
    })
  })
})

describe('the page before', () => {
  test('is the last page noted, before and after the page itself is noted', () => {
    noteAnalyticsRoute('/projects/$projectId/databases')
    expect(getAnalyticsReferrerRoute('/upgrade')).toBe(
      '/projects/$projectId/databases',
    )
    noteAnalyticsRoute('/upgrade')
    expect(getAnalyticsReferrerRoute('/upgrade')).toBe(
      '/projects/$projectId/databases',
    )
    // The same page again, with other search params, is not a new page.
    noteAnalyticsRoute('/upgrade')
    expect(getAnalyticsReferrerRoute('/upgrade')).toBe(
      '/projects/$projectId/databases',
    )
  })

  test('route templates never carry IDs or slugs, on any surface', () => {
    expect(
      getAnalyticsRouteTemplate(
        '/_authenticated/organizations/$orgId/settings/billing',
        '/organizations/6afd9c0e00159ed8a688/settings/billing',
      ),
    ).toBe('/organizations/$orgId/settings/billing')
    expect(
      getAnalyticsRouteTemplate('/_marketing/blog/$slug', '/blog/hello'),
    ).toBe('/blog/$slug')
    expect(getAnalyticsRouteTemplate(undefined, '/pricing')).toBe('/pricing')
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

describe('upgrade entry points', () => {
  test('each variant of the upgrade entry test shows its ways in', () => {
    expect(getUpgradeEntryPoints('header')).toEqual({
      header: true,
      column: false,
    })
    expect(getUpgradeEntryPoints('column')).toEqual({
      header: false,
      column: true,
    })
    expect(getUpgradeEntryPoints('both')).toEqual({
      header: true,
      column: true,
    })
  })

  test('anything else keeps the header button alone', () => {
    expect(getUpgradeEntryPoints('control')).toEqual({
      header: true,
      column: false,
    })
  })

  test('upgrade page events report the upgrade entry test', () => {
    expect(UPGRADE_EXPERIMENT).toBe(UPGRADE_ENTRY_TEST)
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
