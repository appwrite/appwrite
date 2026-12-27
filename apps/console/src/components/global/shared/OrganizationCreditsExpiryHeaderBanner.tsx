import { useEffect, useMemo, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { Clock, X } from 'lucide-react'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import {
  HeaderAlertBar,
  headerAlertGhostButtonClass,
  headerAlertOutlineButtonClass,
  headerAlertTextButtonClass,
} from '@/components/global/shared/HeaderAlertBar'
import {
  formatCurrency,
  getOrganizationCurrency,
} from '@/components/pages/organizations/$orgId/billing/utils'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  creditsExpiryBannerId,
  summarizeExpiringCredits,
} from '@/lib/billing/expiring-credits'
import { useT } from '@/lib/i18n/translate'
import { useDismissConsoleBanner } from '@/lib/react-query/hooks/auth'
import {
  canSeeOrganizationBilling,
  organizationExpiringCreditsQueryOptions,
  organizationQueryOptions,
  useOrganizationScopes,
} from '@/lib/react-query/hooks/organizations'
import { isConsoleBannerDismissed, type UserPrefs } from '@/lib/user-prefs-keys'
import { cn } from '@/lib/utils'
import { resolveOrganizationCanonicalPlan } from '@/lib/utils/plan-filter'
import { analyticsAttrs } from '@/lib/analytics-actions'

type OrganizationCreditsExpiryHeaderBannerProps = {
  organizationId: string | null | undefined
  /** Another billing alert is showing; it wins and this one stays quiet. */
  suppressed?: boolean
}

/**
 * Warns a Free organization that unused credits expire soon. Credits only pay
 * paid-plan invoices, so upgrading is the only way to use them.
 *
 * Never on the critical path: the credits request waits for the browser to go
 * idle after the page renders, stays out of the initial loader, and is cached
 * for an hour. Paid, self-hosted and billing-restricted viewers never send it.
 */
export function OrganizationCreditsExpiryHeaderBanner({
  organizationId,
  suppressed = false,
}: OrganizationCreditsExpiryHeaderBannerProps) {
  const t = useT()
  const { account } = useAuth()
  const { features } = useConsoleProfile()
  const dismissBanner = useDismissConsoleBanner()
  const [dismissedId, setDismissedId] = useState<string | null>(null)

  // Already loaded by the surrounding chrome, so this reads the cache.
  const { data: organization } = useQuery(
    organizationQueryOptions(features.billing ? organizationId : undefined),
  )
  const isFree =
    !!organization &&
    resolveOrganizationCanonicalPlan({
      billingPlan: organization.billingPlan,
      billingPlanId: organization.billingPlanId,
    }) === 'free'
  // Billing is org-level, so resolve org-wide even inside a project.
  const { access, isLoading: scopesLoading } = useOrganizationScopes(
    isFree ? organizationId : undefined,
    undefined,
    { projectId: null },
  )

  const eligible =
    !!organizationId &&
    !suppressed &&
    features.billing &&
    isFree &&
    !scopesLoading &&
    canSeeOrganizationBilling(access)

  const idle = useIdleAfterRender(eligible)
  // A cached result renders right away; only the first request waits for idle.
  const { data: credits } = useQuery({
    ...organizationExpiringCreditsQueryOptions(organizationId),
    enabled: eligible && idle,
  })

  const expiring = useMemo(
    () => (credits ? summarizeExpiringCredits(credits, new Date()) : null),
    [credits],
  )

  if (!eligible || !expiring || !organizationId) return null

  const bannerId = creditsExpiryBannerId(organizationId, expiring)
  const dismissed =
    dismissedId === bannerId ||
    isConsoleBannerDismissed(
      (account as { prefs?: UserPrefs } | null | undefined)?.prefs,
      bannerId,
    )
  if (dismissed) return null

  const amount = formatCurrency(
    expiring.amount,
    getOrganizationCurrency(organization),
  )
  const headline = (
    expiring.daysLeft <= 0
      ? t('{amount} in credits expire today.')
      : expiring.daysLeft === 1
        ? t('{amount} in credits expire tomorrow.')
        : t('{amount} in credits expire in {days} days.').replace(
            '{days}',
            String(expiring.daysLeft),
          )
  ).replace('{amount}', amount)
  const [beforeDate, afterDate = ''] = t(
    'Credits only apply to paid plans. Upgrade before {date} to use them.',
  ).split('{date}')

  return (
    <HeaderAlertBar
      variant="warning"
      icon={Clock}
      role="status"
      action={
        <div className="flex items-center gap-2">
          <Link
            to="/organizations/$orgId/settings/billing"
            params={{ orgId: organizationId }}
            hash="available-credits"
            className={headerAlertTextButtonClass('warning')}
          >
            {t('View credits')}
          </Link>
          <Link
            to="/upgrade"
            search={{ orgId: organizationId }}
            className={headerAlertOutlineButtonClass('warning')}
            {...analyticsAttrs('credits-expiry-banner-upgrade')}
          >
            {t('Upgrade plan')}
          </Link>
          {/* Pinned to the corner on phones, where the action wraps below. */}
          <button
            type="button"
            className={cn(
              headerAlertGhostButtonClass('warning'),
              'absolute end-2 top-2 px-2 sm:static sm:px-3',
            )}
            disabled={dismissBanner.isPending}
            aria-label={t('Dismiss banner')}
            onClick={() => {
              setDismissedId(bannerId)
              dismissBanner.mutate(bannerId)
            }}
          >
            <X className="size-4" />
          </button>
        </div>
      }
    >
      <p className="pe-8 sm:pe-0">
        <span className="font-semibold">{headline}</span>{' '}
        <span className="font-normal">
          {beforeDate}
          <DateTooltip
            date={expiring.expiresAt}
            showFormattedDate
            className="underline decoration-dotted underline-offset-2"
          />
          {afterDate}
        </span>
      </p>
    </HeaderAlertBar>
  )
}

/**
 * True once the browser is idle after the first render (or 3 s at most), so a
 * background request never competes with the page's own requests and paint.
 */
function useIdleAfterRender(active: boolean): boolean {
  const [idle, setIdle] = useState(false)

  useEffect(() => {
    if (!active || idle) return
    const markIdle = () => setIdle(true)
    if (typeof window.requestIdleCallback === 'function') {
      const id = window.requestIdleCallback(markIdle, { timeout: 3000 })
      return () => window.cancelIdleCallback(id)
    }
    const timer = window.setTimeout(markIdle, 1500)
    return () => window.clearTimeout(timer)
  }, [active, idle])

  return idle
}
