/**
 * Analytics for the upgrade page (`/upgrade`, the change-plan wizard).
 *
 * Every event sent while the page is open, clicks included, carries the page
 * context:
 * - `source`: the tagged button that opened the page (`header-upgrade`,
 *   `pricing-start-pro`), `external` when the page was loaded from outside the
 *   Console (email, bookmark, another site), or `untagged` for an in-app link
 *   without an analytics tag.
 * - `mode`: `create` (new organization) or `change` (existing organization).
 * - `from_plan`: the organization's plan when the page opened (`none` to create).
 * - `experiment` / `variant`: the A/B test in `UPGRADE_EXPERIMENT` (`none`
 *   and its control outside the test's window).
 *
 * The page sends its own lifecycle events (ids `upgrade-page-*` in
 * `ANALYTICS_ACTIONS`): viewed, plan selected, payment method added or failed,
 * coupon applied, estimate failed, submitted, payment authentication,
 * completed or failed, and left (the visit ended without completing). Every
 * event carries `action`, and every id on the page starts with `upgrade-`, so a
 * report can group the whole page with one `event:props:action` query.
 */

import { isAppwriteException } from '@/lib/appwrite/exception'
import { type AbTest, UPGRADE_ENTRY_TEST } from '@/lib/ab-tests'
import {
  type AnalyticsProps,
  getRecentAnalyticsAction,
  trackEvent,
} from '@/lib/analytics'
import {
  ANALYTICS_ACTIONS,
  type AnalyticsActionId,
} from '@/lib/analytics-actions'
import { StripePaymentError } from '@/lib/utils/stripe-error'

export const UPGRADE_PAGE_ROUTE = '/upgrade'

/** A tagged click older than this did not open the page. */
const SOURCE_MAX_AGE_MS = 30_000

export type UpgradePageEventId = Extract<
  AnalyticsActionId,
  `upgrade-page-${string}`
>

export function trackUpgradePageEvent(
  id: UpgradePageEventId,
  props: AnalyticsProps = {},
) {
  trackEvent(
    ANALYTICS_ACTIONS[id],
    { ...props, action: id },
    { routePath: UPGRADE_PAGE_ROUTE },
  )
}

export type UpgradePageEntry = {
  source: string
  /** Epoch ms the visit started: the click, or the document load. */
  startedAt: number
}

/**
 * What opened the page and when. A tagged click in the last 30 seconds wins,
 * unless it was on the page itself (`upgrade-*`): a reload after one of those
 * is not a new entry.
 */
export function getUpgradePageEntry({
  now = Date.now(),
  recent = getRecentAnalyticsAction(),
  landedOnPage = isDocumentLoadedAt(UPGRADE_PAGE_ROUTE),
  documentStartedAt = getDocumentStartedAt(),
}: {
  now?: number
  recent?: { action: string; at: number } | null
  landedOnPage?: boolean
  documentStartedAt?: number
} = {}): UpgradePageEntry {
  if (
    recent &&
    now - recent.at <= SOURCE_MAX_AGE_MS &&
    !recent.action.startsWith('upgrade-')
  ) {
    return { source: recent.action, startedAt: recent.at }
  }
  if (landedOnPage) return { source: 'external', startedAt: documentStartedAt }
  return { source: 'untagged', startedAt: now }
}

/** Whether this document was loaded at `pathname` (a landing or a reload). */
function isDocumentLoadedAt(pathname: string) {
  if (typeof performance === 'undefined') return false
  const [navigation] = performance.getEntriesByType('navigation')
  if (!navigation) return false
  try {
    return new URL(navigation.name).pathname === pathname
  } catch {
    return false
  }
}

function getDocumentStartedAt() {
  return typeof performance === 'undefined'
    ? Date.now()
    : Math.round(performance.timeOrigin)
}

/** Time from entry until the plans could be picked. */
export function getLoadBucket(ms: number) {
  if (ms < 1_000) return '<1s'
  if (ms < 2_000) return '1-2s'
  if (ms < 4_000) return '2-4s'
  if (ms < 8_000) return '4-8s'
  return '8s+'
}

/** Time on the page, from view to completion or leaving. */
export function getDurationBucket(ms: number) {
  if (ms < 30_000) return '<30s'
  if (ms < 120_000) return '30s-2m'
  if (ms < 300_000) return '2-5m'
  if (ms < 900_000) return '5-15m'
  return '15m+'
}

/**
 * A failure's cause as a short, stable code: Stripe's decline or error code,
 * the API's error type, or `network`. Never the message: it can carry
 * card or account details and has unbounded values.
 */
export function getUpgradeFailureReason(error: unknown) {
  if (error instanceof StripePaymentError) return error.code
  if (isAppwriteException(error)) {
    return error.type || `http_${error.code || 'error'}`
  }
  if (error instanceof TypeError) return 'network'
  return 'unknown'
}

/**
 * The A/B test the upgrade page's events report as `experiment` and
 * `variant` (see `src/lib/ab-tests.ts`), so the daily upgrade page report
 * splits its funnel by them.
 */
export const UPGRADE_EXPERIMENT: AbTest = UPGRADE_ENTRY_TEST

/**
 * The ways into the upgrade page a Free organization gets in an
 * `UPGRADE_ENTRY_TEST` variant. Any other value keeps the header button alone.
 */
export function getUpgradeEntryPoints(variant: string) {
  return {
    header: variant !== 'column',
    column: variant === 'column' || variant === 'both',
  }
}
