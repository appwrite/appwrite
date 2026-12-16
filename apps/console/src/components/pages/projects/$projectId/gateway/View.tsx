import { useState } from 'react'
import { Link, useParams } from '@tanstack/react-router'
import { KeyRound } from 'lucide-react'
import { toast } from 'sonner'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import { analyticsAttrs } from '@/lib/analytics-actions'
import type { GatewayProvider } from '@/lib/appwrite/gateway'
import { DEFAULT_AI_DATA_POLICY } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useAIDataPolicy,
  useDeleteGatewayProvider,
  useGatewayProviders,
  useUpdateGatewayProvider,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { closeDialogBeforeOverlayUnmount } from '@/lib/utils/overlay-lock'
import { AIPlanGate, useProjectSupportsAI } from '../shared/AIPlanGate'
import { DeleteProviderDialog } from './_components/DeleteProviderDialog'
import { DisabledTooltip } from './_components/DisabledTooltip'
import { GatewayServiceHeader } from './_components/GatewayServiceHeader'
import { LoadErrorCard } from './_components/LoadErrorCard'
import { ProviderRowActions } from './_components/ProviderRowActions'
import { ProvidersTable } from './_components/ProvidersTable'
import {
  getProviderUpdateType,
  useGatewayAccess,
} from './_components/use-gateway-access'

/** What the table shows behind the upgrade curtain. Sample data, never sent. */
const PREVIEW_PROVIDERS: GatewayProvider[] = [
  {
    $id: 'appwrite',
    $createdAt: '',
    $updatedAt: '',
    name: 'Appwrite',
    provider: 'appwrite',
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
    provider: 'openai',
    enabled: true,
    models: [],
    endpoint: '',
    retention: false,
    training: false,
    region: 'us',
    hint: 'sk-pro…x7Qd',
  },
  {
    $id: 'anthropic',
    $createdAt: '',
    $updatedAt: '',
    name: 'Anthropic',
    provider: 'anthropic',
    enabled: true,
    models: ['claude-sonnet-*'],
    endpoint: '',
    retention: false,
    training: false,
    region: 'eu',
    hint: 'sk-ant…f3a9',
  },
]

/** Gateway, Providers tab: Appwrite's models and the providers a project brought keys for. */
export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const pid = projectId as string
  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(pid)
  const { canWriteProviders, canCreateGenerations } = useGatewayAccess(pid)

  // The API refuses the Gateway on a plan without AI, so nothing is asked.
  const gatewayProjectId = supportsAI ? pid : null
  const { providers, isLoading, isFetching, error, refetch } =
    useGatewayProviders(gatewayProjectId)
  const policyQuery = useAIDataPolicy(gatewayProjectId)
  const policy = policyQuery.data ?? DEFAULT_AI_DATA_POLICY

  const updateMutation = useUpdateGatewayProvider(pid)
  const deleteMutation = useDeleteGatewayProvider(pid)
  const [providerToDelete, setProviderToDelete] =
    useState<GatewayProvider | null>(null)

  const writeTooltip = canWriteProviders
    ? undefined
    : t("You don't have permission to add providers.")
  const hasOwnProviders = providers.length > 1

  const handleToggleEnabled = (provider: GatewayProvider) => {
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
        <GatewayServiceHeader projectId={pid} activeTab="providers" />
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
      <GatewayServiceHeader
        projectId={pid}
        activeTab="providers"
        showRefresh
        onRefresh={() => {
          void refetch()
          void policyQuery.refetch()
        }}
        isRefreshing={isFetching}
        createLabel={t('Add provider')}
        createTo="/projects/$projectId/gateway/providers/create"
        createParams={{ projectId: pid }}
        createAnalyticsAction="create-gateway-provider"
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
                          to="/projects/$projectId/gateway/providers/create"
                          params={{ projectId: pid }}
                          {...analyticsAttrs('create-gateway-provider')}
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
