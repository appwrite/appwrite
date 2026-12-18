import { useEffect, useRef, useState } from 'react'
import { Link, useNavigate, useSearch } from '@tanstack/react-router'
import { Info, Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import type { Models } from '@appwrite.io/console'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { FiltersPopover } from '@/components/global/shared/FiltersPopover'
import { Pagination } from '@/components/global/shared/Pagination'
import { Button } from '@/components/ui/button'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { useT } from '@/lib/i18n/translate'
import {
  useAIModels,
  useProject,
  useUpdateAIProvider,
} from '@/lib/react-query/hooks'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import {
  aiModelsFilterColumns,
  encodeSort,
  getAIModelsFilterQueries,
  mapToQueryParam,
  type CompactFilterKey,
} from '@/lib/table-filters'
import { parseListSearch } from '@/lib/table-filters/url'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DisabledTooltip } from '../../_components/DisabledTooltip'
import { LoadErrorCard } from '../../_components/LoadErrorCard'
import {
  getProviderUpdateType,
  isAppwriteProvider,
} from '../../_components/use-ai-access'
import { ModelDrawer } from './_components/ModelDrawer'
import { ModelsTable } from './_components/ModelsTable'
import { ProviderHeader } from './_components/ProviderHeader'
import { ProviderPageFallback } from './_components/ProviderPageFallback'
import { useProviderPage } from './_components/use-provider-page'

const SEARCH_DEBOUNCE_MS = 300

/** Models are listed by ID unless another order is picked. */
const MODELS_DEFAULT_SORT_BY = '$id'
const MODELS_DEFAULT_SORT_ORDER = 'asc'
const MODELS_DEFAULT_SORT_PARAM = encodeSort(
  MODELS_DEFAULT_SORT_BY,
  MODELS_DEFAULT_SORT_ORDER,
)

type ModelsListSearch = {
  search?: string
  page?: number
  limit?: number
  query?: string
  sort?: string
}

/** A provider's page, Models tab: the text models it offers to the project. */
export function View() {
  const t = useT()
  const navigate = useNavigate()
  const page = useProviderPage()
  const { projectId, providerId, provider } = page

  const routeSearch = useSearch({ strict: false }) as ModelsListSearch
  const {
    search: urlSearch,
    page: urlPage,
    limit: urlLimit,
    filterMap,
    sort: urlSort,
  } = parseListSearch(routeSearch, { limit: DEFAULT_PAGE_SIZE })
  const filterQueries = getAIModelsFilterQueries(filterMap, providerId)
  const sortBy = urlSort?.sortBy ?? MODELS_DEFAULT_SORT_BY
  const sortOrder = urlSort?.sortOrder ?? MODELS_DEFAULT_SORT_ORDER
  const encodedSort = urlSort ? encodeSort(sortBy, sortOrder) : undefined
  const hasFilters = filterMap.size > 0
  const { project } = useProject(projectId)
  const [filtersOpen, setFiltersOpen] = useState(false)

  const [searchInput, setSearchInput] = useState(urlSearch ?? '')
  const debouncedSearch = useDebouncedValue(
    searchInput.trim(),
    SEARCH_DEBOUNCE_MS,
  )
  const [selectedModel, setSelectedModel] = useState<Models.AiModel | null>(
    null,
  )
  const updateMutation = useUpdateAIProvider(projectId)

  // A disabled provider refuses to list its models, so it is not asked.
  const canListModels = !!provider && provider.enabled
  const {
    models,
    total,
    isLoading,
    isFetching,
    error: modelsError,
    refetch: refetchModels,
  } = useAIModels(
    page.supportsAI ? projectId : null,
    providerId,
    urlPage - 1,
    urlLimit,
    urlSearch,
    canListModels,
    { filterQueries, sortBy, sortOrder },
  )

  const setListSearch = (next: ModelsListSearch) => {
    void navigate({
      to: '/projects/$projectId/ai/providers/$providerId',
      params: { projectId, providerId },
      search: {
        search: next.search || undefined,
        page: next.page && next.page > 1 ? next.page : undefined,
        limit:
          next.limit && next.limit !== DEFAULT_PAGE_SIZE
            ? next.limit
            : undefined,
        query: next.query || undefined,
        sort: next.sort || undefined,
      },
      replace: true,
    })
  }

  /** Back to the first page, with the filters or order changed. */
  const setListFilters = (next: { query?: string; sort?: string }) =>
    setListSearch({
      search: urlSearch,
      limit: urlLimit,
      query: 'query' in next ? next.query : routeSearch.query,
      sort: 'sort' in next ? next.sort : encodedSort,
    })

  const applyFilter = (
    compactKey: CompactFilterKey,
    queryStr: string,
    replaceKey?: CompactFilterKey,
  ) => {
    const nextMap = new Map(filterMap)
    if (replaceKey) nextMap.delete(replaceKey)
    nextMap.set(compactKey, queryStr)
    setListFilters({ query: mapToQueryParam(nextMap) || undefined })
  }

  const removeFilter = (compactKey: CompactFilterKey) => {
    const nextMap = new Map(filterMap)
    nextMap.delete(compactKey)
    setListFilters({ query: mapToQueryParam(nextMap) || undefined })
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
      to: '/projects/$projectId/ai/providers/$providerId',
      params: { projectId, providerId },
      search: (prev: ModelsListSearch) => ({
        search: debouncedSearch || undefined,
        limit: urlLimit !== DEFAULT_PAGE_SIZE ? urlLimit : undefined,
        query: prev.query,
        sort: prev.sort,
      }),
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
        to="/projects/$projectId/ai/providers/$providerId/settings"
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
        filterTrigger={
          <FiltersPopover
            open={filtersOpen}
            onOpenChange={setFiltersOpen}
            columns={aiModelsFilterColumns}
            filterMap={filterMap}
            onRemoveFilter={removeFilter}
            onClearAll={() => {
              setListFilters({ query: undefined })
              setFiltersOpen(false)
            }}
            onApplyFilter={applyFilter}
            resourceLabel={t('models')}
            filterScope="ai.models"
            onApplyQuery={(queryParam, sortParam) =>
              setListFilters({ query: queryParam, sort: sortParam })
            }
            sortBy={sortBy}
            sortOrder={sortOrder}
            onSortChange={(nextSortBy, nextSortOrder) => {
              const next = encodeSort(nextSortBy, nextSortOrder)
              setListFilters({
                sort: next === MODELS_DEFAULT_SORT_PARAM ? undefined : next,
              })
            }}
            defaultSortParam={MODELS_DEFAULT_SORT_PARAM}
            onReset={() => {
              setSearchInput('')
              setListSearch({ limit: urlLimit })
            }}
            teamId={project?.teamId}
          />
        }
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
            icon={AI_PRODUCT_ICON}
            variant="card"
            title={t('This provider is disabled')}
            description={t(
              'A disabled provider refuses generations and does not list its models.\nEnable it to use its models again.',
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
        ) : total === 0 && (urlSearch || hasFilters) ? (
          <EmptyState
            icon={AI_PRODUCT_ICON}
            isEmpty={false}
            hasFilters
            variant="card"
          />
        ) : total === 0 ? (
          <EmptyState
            icon={AI_PRODUCT_ICON}
            variant="card"
            title={
              provider.models.length > 0
                ? t('No model matches the allowed models')
                : t('This provider does not list its models')
            }
            description={
              provider.models.length > 0
                ? t(
                    'None of the models the provider lists matches its allowed models.\nA model that the allowed models name exactly can still be used.',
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
                  query: routeSearch.query,
                  sort: encodedSort,
                })
              }
              onPageSizeChange={(nextLimit) =>
                setListSearch({
                  search: urlSearch,
                  limit: nextLimit,
                  query: routeSearch.query,
                  sort: encodedSort,
                })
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
