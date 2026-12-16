import { useParams } from '@tanstack/react-router'
import { Route } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import {
  ComingSoon,
  GATEWAY_ROUTER_INTEREST_FEATURE_ID,
} from '../_components/ComingSoon'
import { GatewayServiceHeader } from '../_components/GatewayServiceHeader'

/** The router is not built yet: the tab says what is planned and collects interest. */
export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false }) as { projectId: string }

  return (
    <div className="flex flex-col">
      <GatewayServiceHeader
        projectId={projectId}
        activeTab="router"
        hideToolbar
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        <ComingSoon
          featureId={GATEWAY_ROUTER_INTEREST_FEATURE_ID}
          analyticsAction="notify-gateway-router"
          title={t('Router')}
          description={t(
            'One model name that picks the real model for each request, by price, latency or your own order, and falls back to the next one when a provider fails.',
          )}
          emptyTitle={t('The router is coming soon')}
          emptyDescription={t(
            'Get notified when a router can be added to your project.',
          )}
          notifyOnMessage={t(
            "You'll be notified when the router is available.",
          )}
          notifyOffMessage={t("You'll no longer be notified about the router.")}
          icon={Route}
        />
      </div>
    </div>
  )
}
