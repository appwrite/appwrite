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
 * - `experiment` / `variant`: the running upgrade-page experiment.
 *
 * The page sends its own lifecycle events (ids `upgrade-page-*` in
 * `ANALYTICS_ACTIONS`): viewed, plan selected, payment method added or failed,
 * coupon applied, estimate failed, submitted, payment authentication,
 * completed or failed, and left (the visit ended without completing). Every
 * event carries `action`, and every id on the page starts with `upgrade-`, so a
 * report can group the whole page with one `event:props:action` query.
 */

import { AppwriteException } from '@appwrite.io/console'
import {
  type AnalyticsProps,
  getRecentAnalyticsAction,
  trackEvent,
} from '@/lib/analytics'
import {
  ANALYTICS_ACTIONS,
  type AnalyticsActionId,
} from '@/lib/analytics-actions'
import { StripePaymentError } from '@/lib/utils/stripe'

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
  if (error instanceof AppwriteException) {
    return error.type || `http_${error.code || 'error'}`
  }
  if (error instanceof TypeError) return 'network'
  return 'unknown'
}

/**
 * The upgrade-page experiment that is running, or `none`.
 *
 * To run one, give it an id and its variants (control first), branch the page
 * on the `variant` the page analytics hook returns, and ship. Accounts are
 * split by a hash of the account id, so a person sees the same variant on
 * every device. Every event on the page carries `experiment` and `variant`, so
 * the daily upgrade page report splits its funnel by them.
 *
 * localStorage `debug:upgradeVariant` forces a variant in this browser.
 */
export const UPGRADE_EXPERIMENT: {
  id: string
  variants: readonly [string, ...string[]]
} = { id: 'none', variants: ['control'] }

const VARIANT_OVERRIDE_KEY = 'debug:upgradeVariant'

function readVariantOverride() {
  if (typeof window === 'undefined') return null
  try {
    return window.localStorage.getItem(VARIANT_OVERRIDE_KEY)
  } catch {
    return null
  }
}

/** FNV-1a: a stable, evenly spread split that needs no server. */
function hashString(value: string) {
  let hash = 0x811c9dc5
  for (let index = 0; index < value.length; index++) {
    hash ^= value.charCodeAt(index)
    hash = Math.imul(hash, 0x01000193)
  }
  return hash >>> 0
}

export function getUpgradeVariant(
  accountId: string | null | undefined,
  experiment = UPGRADE_EXPERIMENT,
  override = readVariantOverride(),
) {
  const [control] = experiment.variants
  if (override && experiment.variants.includes(override)) return override
  if (!accountId || experiment.variants.length < 2) return control
  const index =
    hashString(`${experiment.id}:${accountId}`) % experiment.variants.length
  return experiment.variants[index] ?? control
}
