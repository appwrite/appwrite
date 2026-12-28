import { Link } from '@tanstack/react-router'
import { AIGenerationType, AIRegion, type Models } from '@appwrite.io/console'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { DEFAULT_AI_DATA_POLICY, AI_PROVIDER_TYPES } from '@/lib/ai/providers'
import { useT } from '@/lib/i18n/translate'
import {
  getErrorMessage,
  isHttpNotFoundError,
} from '@/lib/utils/error-formatting'
import { AIPlanGate } from '../../../../shared/AIPlanGate'
import { LoadErrorCard } from '../../../_components/LoadErrorCard'
import { ModelsTable } from './ModelsTable'
import { ProviderHeaderPlaceholder } from './ProviderHeader'

const PREVIEW_PARAMETERS = ['messages', 'maxOutputTokens', 'temperature']

/** What the table shows behind the upgrade curtain. Sample data, never sent. */
const PREVIEW_MODELS: Models.AiModel[] = [
  AI_PROVIDER_TYPES.appwrite.exampleModel,
  AI_PROVIDER_TYPES.openai.exampleModel,
  AI_PROVIDER_TYPES.anthropic.exampleModel,
  AI_PROVIDER_TYPES.gemini.exampleModel,
].map((modelId) => ({
  $id: modelId,
  providerId: 'appwrite',
  types: [AIGenerationType.Text],
  contextTokens: 400000,
  maxOutputTokens: 128000,
  supportedParameters: PREVIEW_PARAMETERS,
  retention: false,
  training: false,
  region: AIRegion.Eu,
}))

interface ProviderPageFallbackProps {
  projectId: string
  providerId: string
  organizationId: string | null
  /** The plan is still being read. */
  planLoading: boolean
  supportsAI: boolean
  /** The provider is still being read. */
  isProviderLoading: boolean
  providerError: unknown
  isProviderFetching: boolean
  onRetry: () => void
}

/**
 * What a provider's page shows while it has no provider: the upgrade curtain
 * on a plan without AI, a not found state, or the error with a retry.
 */
export function ProviderPageFallback({
  projectId,
  providerId,
  organizationId,
  planLoading,
  supportsAI,
  isProviderLoading,
  providerError,
  isProviderFetching,
  onRetry,
}: ProviderPageFallbackProps) {
  const t = useT()
  // The route loads the plan and the provider before the page renders.
  if (planLoading || (supportsAI && isProviderLoading)) return null

  const notFound = !providerError || isHttpNotFoundError(providerError)

  return (
    <div className="flex flex-col">
      <ProviderHeaderPlaceholder
        projectId={projectId}
        providerId={providerId}
      />
      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        {!supportsAI ? (
          <AIPlanGate organizationId={organizationId}>
            <ModelsTable
              projectId={projectId}
              providerId="appwrite"
              models={PREVIEW_MODELS}
              policy={DEFAULT_AI_DATA_POLICY}
              className="rounded-none border-0"
            />
          </AIPlanGate>
        ) : notFound ? (
          <EmptyState
            icon={AI_PRODUCT_ICON}
            variant="card"
            title={t('Provider not found')}
            description={t(
              'This provider does not exist in this project, or it was deleted.',
            )}
            action={
              <Button
                variant="outline"
                size="sm"
                className="h-9 text-[13px]"
                asChild
              >
                <Link
                  to="/projects/$projectId/ai/providers"
                  params={{ projectId }}
                >
                  {t('Back to providers')}
                </Link>
              </Button>
            }
          />
        ) : (
          <LoadErrorCard
            title={t('Failed to load provider')}
            message={getErrorMessage(providerError)}
            actions={
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={onRetry}
                disabled={isProviderFetching}
              >
                {t('Try again')}
              </Button>
            }
          />
        )}
      </div>
    </div>
  )
}
