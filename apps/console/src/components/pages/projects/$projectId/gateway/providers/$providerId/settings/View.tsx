import { useEffect, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import { useT } from '@/lib/i18n/translate'
import { useDeleteGatewayProvider } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DeleteProviderDialog } from '../../../_components/DeleteProviderDialog'
import {
  getProviderUpdateType,
  isAppwriteProvider,
} from '../../../_components/use-gateway-access'
import { ProviderHeader } from '../_components/ProviderHeader'
import { ProviderPageFallback } from '../_components/ProviderPageFallback'
import { useProviderPage } from '../_components/use-provider-page'
import {
  ProviderApiKeyCard,
  ProviderEndpointCard,
  ProviderNameCard,
  ProviderStatusCard,
} from './_components/ProviderConnectionCards'
import {
  ProviderDeleteCard,
  ProviderDetailsCard,
} from './_components/ProviderDetailsCards'
import {
  ProviderDataTermsCard,
  ProviderModelsCard,
} from './_components/ProviderRulesCards'

/** A provider's page, Settings tab: everything the update routes change, and delete. */
export function View() {
  const t = useT()
  const navigate = useNavigate()
  const page = useProviderPage()
  const { projectId, providerId } = page

  const deleteMutation = useDeleteGatewayProvider(projectId)
  const [deleteOpen, setDeleteOpen] = useState(false)

  // A deleted provider is gone from the cache before the page is left. The
  // last one read stays on screen until then, instead of a not found state.
  const [lastProvider, setLastProvider] = useState(page.provider)
  if (page.provider && page.provider !== lastProvider) {
    setLastProvider(page.provider)
  }
  const isDeleting = deleteMutation.isPending || deleteMutation.isSuccess
  const provider = page.provider ?? (isDeleting ? lastProvider : undefined)

  // `appwrite` is read-only, as is a provider of a type that has no update
  // route here: its page has the Models tab alone.
  const type = provider ? getProviderUpdateType(provider) : null
  const readOnly = isAppwriteProvider(providerId) || (!!provider && !type)
  useEffect(() => {
    if (!readOnly) return
    void navigate({
      to: '/projects/$projectId/gateway/providers/$providerId',
      params: { projectId, providerId },
      replace: true,
    })
  }, [readOnly, navigate, projectId, providerId])

  if (readOnly) return null

  if (!provider || !type) {
    return (
      <ProviderPageFallback
        projectId={projectId}
        providerId={providerId}
        organizationId={page.organizationId}
        planLoading={page.planLoading}
        supportsAI={page.supportsAI}
        isProviderLoading={page.isProviderLoading}
        providerError={page.providerError}
        isProviderFetching={page.isProviderFetching}
        onRetry={() => void page.refetchProvider()}
      />
    )
  }

  const cardProps = {
    projectId,
    provider,
    type,
    canWrite: page.canWriteProviders,
  }

  const handleDelete = () => {
    deleteMutation.mutate(provider.$id, {
      onSuccess: () => {
        toast.success(t('Provider deleted'))
        void navigate({
          to: '/projects/$projectId/gateway',
          params: { projectId },
        })
      },
      onError: (error) =>
        toast.error(getErrorMessage(error, t('Failed to delete provider'))),
    })
  }

  return (
    <div className="flex flex-col">
      <ProviderHeader
        projectId={projectId}
        provider={provider}
        activeTab="settings"
        canCreateGenerations={page.canCreateGenerations}
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6">
        <div className="space-y-6">
          <ProviderNameCard {...cardProps} />
          <ProviderStatusCard {...cardProps} />
          <ProviderApiKeyCard {...cardProps} />
          {type === 'custom' ? <ProviderEndpointCard {...cardProps} /> : null}
          <ProviderModelsCard {...cardProps} />
          <ProviderDataTermsCard
            {...cardProps}
            policy={page.policy}
            isPolicyLoading={page.isPolicyLoading}
          />
          <ProviderDetailsCard provider={provider} />
          <ProviderDeleteCard
            provider={provider}
            canWrite={page.canWriteProviders}
            isDeleting={isDeleting}
            onDelete={() => setDeleteOpen(true)}
          />
        </div>
      </div>

      <DeleteProviderDialog
        provider={deleteOpen ? provider : null}
        onOpenChange={setDeleteOpen}
        onConfirm={handleDelete}
        isDeleting={isDeleting}
      />
    </div>
  )
}
