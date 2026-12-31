import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { setAnalyticsPageProps } from '@/lib/analytics'
import type { BillingInterval } from '@/lib/billing/annual-plans'
import { getAbTestReportedId, getAbTestVariant } from '@/lib/ab-tests'
import {
  UPGRADE_EXPERIMENT,
  type UpgradePageEntry,
  getDurationBucket,
  getLoadBucket,
  getUpgradeFailureReason,
  getUpgradePageEntry,
  trackUpgradePageEvent,
} from '@/lib/billing/upgrade-analytics'

/** How far a visit got. `failed`: its last submission failed. */
type UpgradeStage = 'viewed' | 'ready' | 'submitted' | 'failed'

type UpgradeVisit = {
  entry: UpgradePageEntry
  /** What the page opened with: the plan change itself updates the org. */
  opened: { mode: string; fromPlan: string } | null
  viewedAt: number
  stage: UpgradeStage
  done: boolean
  left: boolean
  leaveTimer: number | undefined
}

/**
 * The visit in progress. The plan cards hand a downgrade to the plan change
 * wizard in the same commit: the wizard carries on this visit (its source,
 * view and stage) instead of starting one, and the cards don't leave.
 */
let openVisit: UpgradeVisit | null = null

function claimVisit(): UpgradeVisit {
  if (openVisit && !openVisit.left) return openVisit
  const visit: UpgradeVisit = {
    entry: getUpgradePageEntry(),
    opened: null,
    viewedAt: 0,
    stage: 'viewed',
    done: false,
    left: false,
    leaveTimer: undefined,
  }
  // The server renders the page too; only the browser keeps a visit open.
  if (typeof window !== 'undefined') openVisit = visit
  return visit
}

/** The plan change a selection or submission is about. */
export type UpgradeAttempt = {
  /** Canonical target plan (`pro`, `free`). */
  toPlan: string
  /** How the target plan is paid; Free has none. */
  interval?: BillingInterval
  direction: 'upgrade' | 'downgrade' | 'create' | 'same'
}

type UpgradePageAnalyticsOptions = {
  /** The plans (and the organization and its cards) are loaded. */
  ready: boolean
  /** Stripe sent the user back after authentication: not a new visit. */
  paymentReturn: boolean
  mode: 'create' | 'change'
  /** Canonical plan of the organization, `none` when creating one. */
  fromPlan: string
  accountId: string | undefined
  /** Canonical plan `?plan=` asked for, if any. */
  preselectedPlan: string | undefined
  hasCard: boolean
  hasCoupon: boolean
  /** Why submit is unavailable right now; `none` when it is available. */
  blocker: string
}

/**
 * The upgrade page's analytics: page context on every event, the visit's
 * lifecycle events, and the experiment variant. See
 * `src/lib/billing/upgrade-analytics.ts` for the event model.
 */
export function useUpgradePageAnalytics({
  ready,
  paymentReturn,
  mode,
  fromPlan,
  accountId,
  preselectedPlan,
  hasCard,
  hasCoupon,
  blocker,
}: UpgradePageAnalyticsOptions) {
  const [visit] = useState(claimVisit)
  const { entry } = visit
  const variant = useMemo(
    () => getAbTestVariant(UPGRADE_EXPERIMENT, accountId),
    [accountId],
  )
  const blockerRef = useRef(blocker)
  blockerRef.current = blocker

  useEffect(() => {
    if (!ready) return
    visit.opened ??= { mode, fromPlan }
    setAnalyticsPageProps({
      source: entry.source,
      from: entry.from,
      mode: visit.opened.mode,
      from_plan: visit.opened.fromPlan,
      experiment: getAbTestReportedId(UPGRADE_EXPERIMENT),
      variant,
    })
  }, [ready, visit, entry, mode, fromPlan, variant])

  useEffect(() => {
    const current = visit
    if (!ready || current.viewedAt) return
    current.viewedAt = Date.now()
    // The return from 3DS finishes an earlier visit; it is not a new one.
    if (paymentReturn) {
      current.done = true
      return
    }
    trackUpgradePageEvent('upgrade-page-viewed', {
      load: getLoadBucket(current.viewedAt - entry.startedAt),
      preselected: preselectedPlan ?? 'none',
      has_card: hasCard,
      has_coupon: hasCoupon,
    })
  }, [
    ready,
    visit,
    paymentReturn,
    entry.startedAt,
    preselectedPlan,
    hasCard,
    hasCoupon,
  ])

  useEffect(() => {
    const current = visit
    if (ready && blocker === 'none' && current.stage === 'viewed') {
      current.stage = 'ready'
    }
  }, [ready, visit, blocker])

  useEffect(() => {
    const current = visit
    // The wizard taking over from the cards, or StrictMode running cleanup
    // and setup back to back: the visit goes on.
    window.clearTimeout(current.leaveTimer)

    const leave = () => {
      if (!current.viewedAt || current.done || current.left) return
      current.left = true
      trackUpgradePageEvent('upgrade-page-left', {
        stage: current.stage,
        blocker: blockerRef.current,
        duration: getDurationBucket(Date.now() - current.viewedAt),
      })
    }

    // Closing the tab never unmounts the page.
    window.addEventListener('pagehide', leave)
    return () => {
      window.removeEventListener('pagehide', leave)
      current.leaveTimer = window.setTimeout(() => {
        leave()
        setAnalyticsPageProps(null)
        if (openVisit === current) openVisit = null
      }, 0)
    }
  }, [visit])

  const planSelected = useCallback((attempt: UpgradeAttempt) => {
    trackUpgradePageEvent('upgrade-page-plan-selected', {
      to_plan: attempt.toPlan,
      interval: attempt.interval ?? 'none',
      direction: attempt.direction,
    })
  }, [])

  const paymentAdded = useCallback(() => {
    trackUpgradePageEvent('upgrade-page-payment-added')
  }, [])

  const paymentFailed = useCallback((error: unknown) => {
    trackUpgradePageEvent('upgrade-page-payment-failed', {
      reason: getUpgradeFailureReason(error),
    })
  }, [])

  const couponApplied = useCallback(() => {
    trackUpgradePageEvent('upgrade-page-coupon-applied')
  }, [])

  const estimateFailed = useCallback((error: unknown) => {
    trackUpgradePageEvent('upgrade-page-estimate-failed', {
      reason: getUpgradeFailureReason(error),
    })
  }, [])

  const submitted = useCallback(
    (
      attempt: UpgradeAttempt,
      details: { coupon: boolean; budget: boolean; taxId: boolean },
    ) => {
      visit.stage = 'submitted'
      trackUpgradePageEvent('upgrade-page-submitted', {
        to_plan: attempt.toPlan,
        interval: attempt.interval ?? 'none',
        direction: attempt.direction,
        has_coupon: details.coupon,
        has_budget: details.budget,
        has_tax_id: details.taxId,
      })
    },
    [visit],
  )

  const authentication = useCallback((attempt: UpgradeAttempt) => {
    trackUpgradePageEvent('upgrade-page-authentication', {
      to_plan: attempt.toPlan,
      interval: attempt.interval ?? 'none',
      direction: attempt.direction,
    })
  }, [])

  const completed = useCallback(
    (
      attempt: UpgradeAttempt,
      details: {
        authenticated: boolean
        via?: 'redirect'
        organizationDeleted?: boolean
      },
    ) => {
      const current = visit
      current.done = true
      trackUpgradePageEvent('upgrade-page-completed', {
        to_plan: attempt.toPlan,
        interval: attempt.interval ?? 'none',
        direction: attempt.direction,
        authenticated: details.authenticated,
        via: details.via ?? 'page',
        organization_deleted: details.organizationDeleted ?? false,
        duration: getDurationBucket(
          Date.now() - (current.viewedAt || entry.startedAt),
        ),
      })
    },
    [visit, entry.startedAt],
  )

  /** `cause` is the error, or a reason code when nothing was thrown. */
  const failed = useCallback(
    (attempt: UpgradeAttempt, step: string, cause: unknown) => {
      visit.stage = 'failed'
      trackUpgradePageEvent('upgrade-page-failed', {
        to_plan: attempt.toPlan,
        interval: attempt.interval ?? 'none',
        direction: attempt.direction,
        step,
        reason:
          typeof cause === 'string' ? cause : getUpgradeFailureReason(cause),
      })
    },
    [visit],
  )

  return useMemo(
    () => ({
      variant,
      planSelected,
      paymentAdded,
      paymentFailed,
      couponApplied,
      estimateFailed,
      submitted,
      authentication,
      completed,
      failed,
    }),
    [
      variant,
      planSelected,
      paymentAdded,
      paymentFailed,
      couponApplied,
      estimateFailed,
      submitted,
      authentication,
      completed,
      failed,
    ],
  )
}
