import { useState } from 'react'
import { Link, useParams } from '@tanstack/react-router'
import { KeyRound } from 'lucide-react'
import { toast } from 'sonner'
import { AIProviderType, AIRegion, type Models } from '@appwrite.io/console'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { DEFAULT_AI_DATA_POLICY } from '@/lib/ai/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useAIDataPolicy,
  useDeleteAIProvider,
  useAIProviders,
  useUpdateAIProvider,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { closeDialogBeforeOverlayUnmount } from '@/lib/utils/overlay-lock'
import { AIPlanGate, useProjectSupportsAI } from '../../shared/AIPlanGate'
import { DeleteProviderDialog } from './_components/DeleteProviderDialog'
import { AIServiceHeader } from '../_components/AIServiceHeader'
import { DisabledTooltip } from '../_components/DisabledTooltip'
import { LoadErrorCard } from '../_components/LoadErrorCard'
import { ProviderRowActions } from './_components/ProviderRowActions'
import { ProvidersTable } from './_components/ProvidersTable'
import {
  getProviderUpdateType,
  useAIAccess,
} from '../_components/use-ai-access'

/** What the table shows behind the upgrade curtain. Sample data, never sent. */
const PREVIEW_PROVIDERS: Models.AiProvider[] = [
  {
    $id: 'appwrite',
    $createdAt: '',
    $updatedAt: '',
    name: 'Appwrite',
    provider: AIProviderType.Appwrite,
    enabled: true,
    models: [],
    endpoint: '',
    retention: true,
    training: true,
    region: null,
    hint: '',
  },
  {
    $id: 'openai',
    $createdAt: '',
    $updatedAt: '',
    name: 'OpenAI',
    provider: AIProviderType.Openai,
    enabled: true,
    models: [],
    endpoint: '',
    retention: false,
    training: false,
    region: AIRegion.Us,
    hint: 'sk-pro…x7Qd',
  },
  {
    $id: 'anthropic',
    $createdAt: '',
    $updatedAt: '',
    name: 'Anthropic',
    provider: AIProviderType.Anthropic,
    enabled: true,
    models: ['claude-sonnet-*'],
    endpoint: '',
    retention: false,
    training: false,
    region: AIRegion.Eu,
    hint: 'sk-ant…f3a9',
  },
]

/** AI, Providers tab: Appwrite's models and the providers a project brought keys for. */
export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const pid = projectId as string
  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(pid)
  const { canWriteProviders, canCreateGenerations } = useAIAccess(pid)

  // The API refuses providers on a plan without AI, so nothing is asked.
  const aiProjectId = supportsAI ? pid : null
  const { providers, isLoading, isFetching, error, refetch } =
    useAIProviders(aiProjectId)
  const policyQuery = useAIDataPolicy(aiProjectId)
  const policy = policyQuery.data ?? DEFAULT_AI_DATA_POLICY

  const updateMutation = useUpdateAIProvider(pid)
  const deleteMutation = useDeleteAIProvider(pid)
  const [providerToDelete, setProviderToDelete] =
    useState<Models.AiProvider | null>(null)

  const writeTooltip = canWriteProviders
    ? undefined
    : t("You don't have permission to add providers.")
  const hasOwnProviders = providers.length > 1

  const handleToggleEnabled = (provider: Models.AiProvider) => {
    const type = getProviderUpdateType(provider)
    if (!type) return
    const enabled = !provider.enabled
    updateMutation.mutate(
      { type, providerId: provider.$id, enabled },
      {
        onSuccess: () =>
          toast.success(
            enabled ? t('Provider enabled') : t('Provider disabled'),
          ),
        onError: (mutationError) =>
          toast.error(
            getErrorMessage(mutationError, t('Failed to update provider')),
          ),
      },
    )
  }

  const handleDelete = () => {
    if (!providerToDelete) return
    const providerId = providerToDelete.$id
    // The row that opened the dialog is gone once the list is read again.
    closeDialogBeforeOverlayUnmount(() => setProviderToDelete(null))
    deleteMutation.mutate(providerId, {
      onSuccess: () => toast.success(t('Provider deleted')),
      onError: (mutationError) =>
        toast.error(
          getErrorMessage(mutationError, t('Failed to delete provider')),
        ),
    })
  }

  if (planLoading || !supportsAI) {
    return (
      <div className="flex flex-col">
        <AIServiceHeader projectId={pid} activeTab="providers" />
        <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
          {planLoading ? null : (
            <AIPlanGate organizationId={organizationId}>
              <ProvidersTable
                projectId={pid}
                providers={PREVIEW_PROVIDERS}
                policy={DEFAULT_AI_DATA_POLICY}
                className="rounded-none border-0"
              />
            </AIPlanGate>
          )}
        </div>
      </div>
    )
  }

  return (
    <div className="flex flex-col">
      <AIServiceHeader
        projectId={pid}
        activeTab="providers"
        showRefresh
        onRefresh={() => {
          void refetch()
          void policyQuery.refetch()
        }}
        isRefreshing={isFetching}
        createLabel={t('Add provider')}
        createTo="/projects/$projectId/ai/providers/create"
        createParams={{ projectId: pid }}
        createAnalyticsAction="create-ai-provider"
        createDisabled={!canWriteProviders}
        createDisabledTooltip={writeTooltip}
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        {error && providers.length === 0 ? (
          <LoadErrorCard
            title={t('Failed to load providers')}
            message={getErrorMessage(error)}
            actions={
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void refetch()}
                disabled={isFetching}
              >
                {t('Try again')}
              </Button>
            }
          />
        ) : isLoading ? null : (
          <>
            <ProvidersTable
              projectId={pid}
              providers={providers}
              policy={policy}
              renderActions={(provider) => (
                <ProviderRowActions
                  projectId={pid}
                  provider={provider}
                  canWrite={canWriteProviders}
                  canCreateGenerations={canCreateGenerations}
                  togglePending={updateMutation.isPending}
                  onToggleEnabled={handleToggleEnabled}
                  onDelete={setProviderToDelete}
                />
              )}
            />

            {hasOwnProviders ? null : (
              <EmptyState
                icon={KeyRound}
                variant="card"
                className="mt-4"
                title={t('Bring your own key (BYOK)')}
                description={t(
                  'Appwrite models work out of the box. Add an OpenAI, Anthropic, Gemini, OpenRouter or any OpenAI-compatible provider to call its models with your own key, contract and pricing.',
                )}
                action={
                  <DisabledTooltip tooltip={writeTooltip}>
                    {canWriteProviders ? (
                      <Button size="sm" className="h-9 text-[13px]" asChild>
                        <Link
                          to="/projects/$projectId/ai/providers/create"
                          params={{ projectId: pid }}
                          {...analyticsAttrs('create-ai-provider')}
                        >
                          {t('Add provider')}
                        </Link>
                      </Button>
                    ) : (
                      <Button
                        type="button"
                        size="sm"
                        className="h-9 text-[13px]"
                        disabled
                      >
                        {t('Add provider')}
                      </Button>
                    )}
                  </DisabledTooltip>
                }
              />
            )}
          </>
        )}
      </div>

      <DeleteProviderDialog
        provider={providerToDelete}
        onOpenChange={(open) => {
          if (!open) setProviderToDelete(null)
        }}
        onConfirm={handleDelete}
        isDeleting={deleteMutation.isPending}
      />
    </div>
  )
}
