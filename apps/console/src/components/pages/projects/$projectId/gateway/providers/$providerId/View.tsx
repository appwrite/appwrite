import { useEffect, useRef, useState } from 'react'
import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { Info, Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { Button } from '@/components/ui/button'
import type { GatewayModel } from '@/lib/appwrite/gateway'
import { GATEWAY_PRODUCT_ICON } from '@/lib/gateway/product-icon'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { useT } from '@/lib/i18n/translate'
import {
  useGatewayModels,
  useUpdateGatewayProvider,
} from '@/lib/react-query/hooks'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import { parseListSearch } from '@/lib/table-filters/url'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DisabledTooltip } from '../../_components/DisabledTooltip'
import { LoadErrorCard } from '../../_components/LoadErrorCard'
import {
  getProviderUpdateType,
  isAppwriteProvider,
} from '../../_components/use-gateway-access'
import { ModelDrawer } from './_components/ModelDrawer'
import { ModelsTable } from './_components/ModelsTable'
import { ProviderHeader } from './_components/ProviderHeader'
import { ProviderPageFallback } from './_components/ProviderPageFallback'
import { useProviderPage } from './_components/use-provider-page'

const SEARCH_DEBOUNCE_MS = 300

/** A provider's page, Models tab: the text models it offers to the project. */
export function View() {
  const t = useT()
  const navigate = useNavigate()
  const page = useProviderPage()
  const { projectId, providerId, provider } = page

  const routeSearch = useSearch({ strict: false }) as {
    search?: string
    page?: number
    limit?: number
  }
  const {
    search: urlSearch,
    page: urlPage,
    limit: urlLimit,
  } = parseListSearch(routeSearch, { limit: DEFAULT_PAGE_SIZE })

  const [searchInput, setSearchInput] = useState(urlSearch ?? '')
  const debouncedSearch = useDebouncedValue(
    searchInput.trim(),
    SEARCH_DEBOUNCE_MS,
  )
  const [selectedModel, setSelectedModel] = useState<GatewayModel | null>(null)
  const updateMutation = useUpdateGatewayProvider(projectId)

  // A disabled provider refuses to list its models, so it is not asked.
  const canListModels = !!provider && provider.enabled
  const {
    models,
    total,
    isLoading,
    isFetching,
    error: modelsError,
    refetch: refetchModels,
  } = useGatewayModels(
    page.supportsAI ? projectId : null,
    providerId,
    urlPage - 1,
    urlLimit,
    urlSearch,
    canListModels,
  )

  const setListSearch = (next: {
    search?: string
    page?: number
    limit?: number
  }) => {
    void navigate({
      to: '/projects/$projectId/gateway/providers/$providerId',
      params: { projectId, providerId },
      search: {
        search: next.search || undefined,
        page: next.page && next.page > 1 ? next.page : undefined,
        limit:
          next.limit && next.limit !== DEFAULT_PAGE_SIZE
            ? next.limit
            : undefined,
      },
      replace: true,
    })
  }

  // The search box writes to the URL once typing pauses. A search the URL got
  // some other way, such as the browser's back button, is shown in the box.
  const writtenSearchRef = useRef(urlSearch ?? '')
  useEffect(() => {
    const current = urlSearch ?? ''
    if (current === writtenSearchRef.current) return
    writtenSearchRef.current = current
    setSearchInput(current)
  }, [urlSearch])
  useEffect(() => {
    if (debouncedSearch === writtenSearchRef.current) return
    writtenSearchRef.current = debouncedSearch
    void navigate({
      to: '/projects/$projectId/gateway/providers/$providerId',
      params: { projectId, providerId },
      search: {
        search: debouncedSearch || undefined,
        limit: urlLimit !== DEFAULT_PAGE_SIZE ? urlLimit : undefined,
      },
      replace: true,
    })
  }, [debouncedSearch, navigate, projectId, providerId, urlLimit])

  if (!provider) {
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

  const builtIn = isAppwriteProvider(provider.$id)
  const updateType = getProviderUpdateType(provider)
  const writeTooltip = page.canWriteProviders
    ? undefined
    : t("You don't have permission to update providers.")
  const settingsLink = (
    <Button variant="outline" size="sm" asChild>
      <Link
        to="/projects/$projectId/gateway/providers/$providerId/settings"
        params={{ projectId, providerId }}
      >
        {t('Open settings')}
      </Link>
    </Button>
  )

  const handleEnable = () => {
    if (!updateType) return
    updateMutation.mutate(
      { type: updateType, providerId: provider.$id, enabled: true },
      {
        onSuccess: () => toast.success(t('Provider enabled')),
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to update provider'))),
      },
    )
  }

  return (
    <div className="flex flex-col">
      <ProviderHeader
        projectId={projectId}
        provider={provider}
        activeTab="models"
        canCreateGenerations={page.canCreateGenerations}
        searchPlaceholder={t('Search models...')}
        searchValue={searchInput}
        onSearchChange={setSearchInput}
        showRefresh
        onRefresh={() => void refetchModels()}
        isRefreshing={isFetching}
        hideToolbar={!provider.enabled}
      />

      <div
        className={
          provider.enabled
            ? 'mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6'
            : 'mx-auto w-full max-w-7xl flex-1 px-4 pb-4 pt-4 sm:px-6 sm:pb-6 sm:pt-6'
        }
      >
        {!provider.enabled ? (
          <EmptyState
            icon={GATEWAY_PRODUCT_ICON}
            variant="card"
            title={t('This provider is disabled')}
            description={t(
              'A disabled provider refuses generations and does not list its models. Enable it to use its models again.',
            )}
            action={
              <DisabledTooltip tooltip={writeTooltip}>
                <Button
                  type="button"
                  size="sm"
                  className="h-9 text-[13px]"
                  onClick={handleEnable}
                  disabled={!page.canWriteProviders || updateMutation.isPending}
                >
                  {t('Enable provider')}
                </Button>
              </DisabledTooltip>
            }
          />
        ) : modelsError && models.length === 0 ? (
          <LoadErrorCard
            title={t('Failed to load models')}
            message={getErrorMessage(modelsError)}
            actions={
              <>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() => void refetchModels()}
                  disabled={isFetching}
                >
                  {t('Try again')}
                </Button>
                {builtIn ? null : settingsLink}
              </>
            }
          />
        ) : isLoading ? (
          <div className="rounded-lg border border-border bg-card py-10 text-center">
            <Loader2 className="mx-auto h-5 w-5 animate-spin text-muted-foreground" />
            <p className="mt-3 text-[13px] text-muted-foreground">
              {t('Loading models...')}
            </p>
          </div>
        ) : total === 0 && urlSearch ? (
          <EmptyState
            icon={GATEWAY_PRODUCT_ICON}
            isEmpty={false}
            hasFilters
            variant="card"
          />
        ) : total === 0 ? (
          <EmptyState
            icon={GATEWAY_PRODUCT_ICON}
            variant="card"
            title={
              provider.models.length > 0
                ? t('No model matches the allowed models')
                : t('This provider does not list its models')
            }
            description={
              provider.models.length > 0
                ? t(
                    'None of the models the provider lists matches its allowed models. A model that the allowed models name exactly can still be used.',
                  )
                : t(
                    'Any model name can still be used in a generation, after the provider ID and a slash.',
                  )
            }
            action={provider.models.length > 0 ? settingsLink : undefined}
          />
        ) : (
          <>
            {builtIn ? null : (
              <p className="mb-3 flex items-start gap-2 text-[13px] text-muted-foreground">
                <Info className="mt-0.5 h-4 w-4 shrink-0" />
                <span>
                  {provider.models.length === 0
                    ? t('Every model of this provider can be called.')
                    : provider.models.length === 1
                      ? t(
                          'Only models matching the 1 allowed pattern can be called.',
                        )
                      : t(
                          'Only models matching the {count} allowed patterns can be called.',
                        ).replace(
                          '{count}',
                          String(provider.models.length),
                        )}{' '}
                  {t('Their data terms are the ones set for the provider.')}
                </span>
              </p>
            )}
            <ModelsTable
              projectId={projectId}
              providerId={provider.$id}
              models={models}
              policy={page.policy}
              isPolicyLoading={page.isPolicyLoading}
              canCreateGenerations={page.canCreateGenerations}
              onOpenModel={setSelectedModel}
            />
            <Pagination
              currentPage={urlPage}
              totalItems={total}
              pageSize={urlLimit}
              pageSizeOptions={[10, 25, 50, 100]}
              onPageChange={(nextPage) =>
                setListSearch({
                  search: urlSearch,
                  page: nextPage,
                  limit: urlLimit,
                })
              }
              onPageSizeChange={(nextLimit) =>
                setListSearch({ search: urlSearch, limit: nextLimit })
              }
              itemLabel={t('models')}
            />
            {builtIn ? (
              <p className="mt-3 text-[12px] text-muted-foreground">
                {t(
                  'This list shows text models. Image, speech and video models are not listed by the API.',
                )}
              </p>
            ) : null}
          </>
        )}
      </div>

      <ModelDrawer
        projectId={projectId}
        provider={provider}
        model={selectedModel}
        onOpenChange={(open) => {
          if (!open) setSelectedModel(null)
        }}
        policy={page.policy}
        isPolicyLoading={page.isPolicyLoading}
        canCreateGenerations={page.canCreateGenerations}
      />
    </div>
  )
}
