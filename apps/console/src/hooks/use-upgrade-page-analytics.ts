import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { setAnalyticsPageProps } from '@/lib/analytics'
import { getAbTestReportedId, getAbTestVariant } from '@/lib/ab-tests'
import {
  UPGRADE_EXPERIMENT,
  getDurationBucket,
  getLoadBucket,
  getUpgradeFailureReason,
  getUpgradePageEntry,
  trackUpgradePageEvent,
} from '@/lib/billing/upgrade-analytics'

/** How far a visit got. `failed`: its last submission failed. */
type UpgradeStage = 'viewed' | 'ready' | 'submitted' | 'failed'

/** The plan change a selection or submission is about. */
export type UpgradeAttempt = {
  /** Canonical target plan (`pro`, `free`). */
  toPlan: string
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
  const [entry] = useState(() => getUpgradePageEntry())
  const variant = useMemo(
    () => getAbTestVariant(UPGRADE_EXPERIMENT, accountId),
    [accountId],
  )
  const visit = useRef({
    viewedAt: 0,
    stage: 'viewed' as UpgradeStage,
    done: false,
    left: false,
    leaveTimer: undefined as number | undefined,
  })
  const blockerRef = useRef(blocker)
  blockerRef.current = blocker
  /** What the page opened with: the plan change itself updates the org. */
  const opened = useRef<{ mode: string; fromPlan: string } | null>(null)

  useEffect(() => {
    if (!ready) return
    opened.current ??= { mode, fromPlan }
    setAnalyticsPageProps({
      source: entry.source,
      mode: opened.current.mode,
      from_plan: opened.current.fromPlan,
      experiment: getAbTestReportedId(UPGRADE_EXPERIMENT),
      variant,
    })
  }, [ready, entry.source, mode, fromPlan, variant])

  useEffect(() => {
    const current = visit.current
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
    paymentReturn,
    entry.startedAt,
    preselectedPlan,
    hasCard,
    hasCoupon,
  ])

  useEffect(() => {
    const current = visit.current
    if (ready && blocker === 'none' && current.stage === 'viewed') {
      current.stage = 'ready'
    }
  }, [ready, blocker])

  useEffect(() => {
    const current = visit.current
    // StrictMode runs cleanup and setup back to back: keep the visit open.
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
      }, 0)
    }
  }, [])

  const planSelected = useCallback((attempt: UpgradeAttempt) => {
    trackUpgradePageEvent('upgrade-page-plan-selected', {
      to_plan: attempt.toPlan,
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
      visit.current.stage = 'submitted'
      trackUpgradePageEvent('upgrade-page-submitted', {
        to_plan: attempt.toPlan,
        direction: attempt.direction,
        has_coupon: details.coupon,
        has_budget: details.budget,
        has_tax_id: details.taxId,
      })
    },
    [],
  )

  const authentication = useCallback((attempt: UpgradeAttempt) => {
    trackUpgradePageEvent('upgrade-page-authentication', {
      to_plan: attempt.toPlan,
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
      const current = visit.current
      current.done = true
      trackUpgradePageEvent('upgrade-page-completed', {
        to_plan: attempt.toPlan,
        direction: attempt.direction,
        authenticated: details.authenticated,
        via: details.via ?? 'page',
        organization_deleted: details.organizationDeleted ?? false,
        duration: getDurationBucket(
          Date.now() - (current.viewedAt || entry.startedAt),
        ),
      })
    },
    [entry.startedAt],
  )

  /** `cause` is the error, or a reason code when nothing was thrown. */
  const failed = useCallback(
    (attempt: UpgradeAttempt, step: string, cause: unknown) => {
      visit.current.stage = 'failed'
      trackUpgradePageEvent('upgrade-page-failed', {
        to_plan: attempt.toPlan,
        direction: attempt.direction,
        step,
        reason:
          typeof cause === 'string' ? cause : getUpgradeFailureReason(cause),
      })
    },
    [],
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
