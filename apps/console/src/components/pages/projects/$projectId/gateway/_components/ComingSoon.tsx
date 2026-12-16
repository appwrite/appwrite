import type { ComponentType } from 'react'
import { Check } from 'lucide-react'
import { toast } from 'sonner'
import type { Models } from '@appwrite.io/console'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { analyticsAttrs, type AnalyticsActionId } from '@/lib/analytics-actions'
import { useT } from '@/lib/i18n/translate'
import { useToggleFeatureNotification } from '@/lib/react-query/hooks'
import { parseFeatureNotificationIds } from '@/lib/user-prefs-keys'
import { getErrorMessage } from '@/lib/utils/error-formatting'

/**
 * Feature IDs stored in the account's `featureNotifications` pref when someone
 * asks to hear about a Gateway feature. Must stay free of commas, since that
 * pref is a comma-separated list.
 */
export const GATEWAY_GUARDRAILS_INTEREST_FEATURE_ID = 'gateway-guardrails'
export const GATEWAY_ROUTER_INTEREST_FEATURE_ID = 'gateway-router'

type ComingSoonProps = {
  /** ID kept in the account's `featureNotifications` pref. No commas. */
  featureId: string
  analyticsAction: AnalyticsActionId
  /** Name of the feature, already translated. */
  title: string
  /** What the feature will do, already translated. */
  description: string
  emptyTitle: string
  emptyDescription: string
  /** Toast once interest is registered, already translated. */
  notifyOnMessage: string
  /** Toast once interest is removed, already translated. */
  notifyOffMessage: string
  icon: ComponentType<{ className?: string }>
}

/**
 * A Gateway feature that is not built yet. The card says what is planned and
 * collects interest the way the SAML card does (`SAMLProvidersCard`): one
 * button that reads back the registered state, and a second click removes it.
 */
export function ComingSoon({
  featureId,
  analyticsAction,
  title,
  description,
  emptyTitle,
  emptyDescription,
  notifyOnMessage,
  notifyOffMessage,
  icon,
}: ComingSoonProps) {
  const t = useT()
  const { account } = useAuth()
  const toggleInterest = useToggleFeatureNotification()
  const interested = parseFeatureNotificationIds(
    (account as Models.User<Models.Preferences> | null | undefined)?.prefs,
  ).includes(featureId)

  const handleToggleInterest = async () => {
    try {
      await toggleInterest.mutateAsync(featureId)
      toast.success(interested ? notifyOffMessage : notifyOnMessage)
    } catch (error) {
      toast.error(
        getErrorMessage(error, t('Failed to update notification preferences')),
      )
    }
  }

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="px-6 py-4">
        <h3 className="flex items-center gap-2 text-[15px] font-semibold text-foreground">
          {title}
          <Badge variant="info" className="shrink-0 text-[10px]">
            {t('Coming soon')}
          </Badge>
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">{description}</p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <EmptyState
          icon={icon}
          title={emptyTitle}
          description={emptyDescription}
          isEmpty
          variant="default"
          className="py-2"
          action={
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 text-[12px]"
              onClick={() => void handleToggleInterest()}
              disabled={toggleInterest.isPending}
              aria-pressed={interested}
              {...analyticsAttrs(analyticsAction)}
            >
              {interested ? (
                <>
                  <Check className="h-3.5 w-3.5" />
                  {t('You will be notified')}
                </>
              ) : (
                t('Notify me')
              )}
            </Button>
          }
        />
      </div>
    </div>
  )
}
