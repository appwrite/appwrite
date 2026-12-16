import { useParams } from '@tanstack/react-router'
import { ShieldCheck } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import {
  ComingSoon,
  GATEWAY_GUARDRAILS_INTEREST_FEATURE_ID,
} from '../_components/ComingSoon'
import { GatewayServiceHeader } from '../_components/GatewayServiceHeader'

/** Guardrails are not built yet: the tab says what is planned and collects interest. */
export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false }) as { projectId: string }

  return (
    <div className="flex flex-col">
      <GatewayServiceHeader
        projectId={projectId}
        activeTab="guardrails"
        hideToolbar
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        <ComingSoon
          featureId={GATEWAY_GUARDRAILS_INTEREST_FEATURE_ID}
          analyticsAction="notify-gateway-guardrails"
          title={t('Guardrails')}
          description={t(
            'Rules that flag, redact or block secrets, sensitive data, words and patterns in what goes to a model and in what comes back.',
          )}
          emptyTitle={t('Guardrails are coming soon')}
          emptyDescription={t(
            'Get notified when guardrails can be added to your project.',
          )}
          notifyOnMessage={t(
            "You'll be notified when guardrails are available.",
          )}
          notifyOffMessage={t("You'll no longer be notified about guardrails.")}
          icon={ShieldCheck}
        />
      </div>
    </div>
  )
}
