/**
 * Analytics for the upgrade page (`/upgrade`, the change-plan wizard).
 *
 * Every event sent while the page is open, clicks included, carries the page
 * context:
 * - `source`: what opened the page: the tagged button (`header-upgrade`,
 *   `pricing-start-pro`), `untagged` for a control without an analytics tag
 *   or a navigation without a click, `history` for back or forward, or
 *   `external` when the page was loaded from outside the Console (email,
 *   bookmark, another site, a reload).
 * - `from`: the page before it, as a route template
 *   (`/organizations/$orgId/settings/billing`), or `none` when the page was
 *   the first one loaded. It traces the visits whose source is `untagged`.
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
import { type AbTest, UPGRADE_COLUMN_TEST } from '@/lib/ab-tests'
import {
  type AnalyticsProps,
  UNTAGGED_ACTION,
  getAnalyticsReferrerRoute,
  getRecentAnalyticsAction,
  trackEvent,
} from '@/lib/analytics'
import {
  ANALYTICS_ACTIONS,
  type AnalyticsActionId,
} from '@/lib/analytics-actions'
import { StripePaymentError } from '@/lib/utils/stripe-error'

export const UPGRADE_PAGE_ROUTE = '/upgrade'

/**
 * A click or history step older than this did not open the page. Every click
 * and history step replaces the last one, so this only has to outlast a slow
 * load: about 15% of visits took over 8s to show the plans in December 2026.
 */
const SOURCE_MAX_AGE_MS = 120_000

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
  /** The page before this one, as a route template; `none` if landed on. */
  from: string
  /** Epoch ms the visit started: the click, or the document load. */
  startedAt: number
}

/**
 * What opened the page, from where, and when. The last click or history
 * step in the 2 minutes before wins (`untagged` and `history` included),
 * unless it was on the page itself (`upgrade-*`). A page loaded as a
 * document counts only a tagged click: anything else, a reload included, is
 * `external`.
 */
export function getUpgradePageEntry({
  now = Date.now(),
  recent = getRecentAnalyticsAction(),
  from = getAnalyticsReferrerRoute(UPGRADE_PAGE_ROUTE),
  // The document's first page: coming back to it later, in the same
  // document, is an in-app visit like any other.
  landedOnPage = from === 'none' && isDocumentLoadedAt(UPGRADE_PAGE_ROUTE),
  documentStartedAt = getDocumentStartedAt(),
}: {
  now?: number
  recent?: { action: string; at: number } | null
  from?: string
  landedOnPage?: boolean
  documentStartedAt?: number
} = {}): UpgradePageEntry {
  const opener =
    recent &&
    now - recent.at <= SOURCE_MAX_AGE_MS &&
    !recent.action.startsWith('upgrade-')
      ? recent
      : null

  if (landedOnPage) {
    return opener && isTaggedAction(opener.action)
      ? { source: opener.action, from, startedAt: opener.at }
      : { source: 'external', from, startedAt: documentStartedAt }
  }
  if (opener) return { source: opener.action, from, startedAt: opener.at }
  return { source: UNTAGGED_ACTION, from, startedAt: now }
}

/** A catalog id, rather than `untagged` or `history`. */
function isTaggedAction(action: string) {
  return action in ANALYTICS_ACTIONS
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
export const UPGRADE_EXPERIMENT: AbTest = UPGRADE_COLUMN_TEST

/**
 * The ways into the upgrade page a Free organization gets in an
 * `UPGRADE_COLUMN_TEST` variant: the header button or the usage column. Any
 * other value keeps the header button. The account menu's Upgrade button is
 * not one of them: every Free organization has it.
 */
export function getUpgradeEntryPoints(variant: string) {
  return {
    header: variant !== 'column',
    column: variant === 'column',
  }
}
