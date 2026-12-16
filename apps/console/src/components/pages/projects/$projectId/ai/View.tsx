import { useCallback, useEffect, useState } from 'react'
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { FiltersPopover } from '@/components/global/shared/FiltersPopover'
import { LogRetentionChip } from '@/components/global/shared/LogRetentionChip'
import { Pagination } from '@/components/global/shared/Pagination'
import { Button } from '@/components/ui/button'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  formatActivityLogRetentionLabel,
  getActivityLogRetentionDaysFromPlan,
  hasFiniteActivityLogRetention,
} from '@/lib/activity/activity-log-retention'
import type { AIGenerationType } from '@/lib/appwrite/ai'
import { AI_GENERATION_TYPES } from '@/lib/ai/generations'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import {
  canSeeGatewayProviders,
  canSeeUsageNav,
  canWriteAIGenerations,
} from '@/lib/console-access-checks'
import { GATEWAY_PRODUCT_ICON } from '@/lib/gateway/product-icon'
import {
  aiKeys,
  useDeleteAIGenerations,
  useOrganizationPlan,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { aiGenerationsFilterColumns } from '@/lib/table-filters'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { AIPlanGate, useProjectSupportsAI } from '../shared/AIPlanGate'
import { useProjectConnectDialog } from '../shared/ProjectConnectDialogContext'
import { ServiceHeader } from '../shared/ServiceHeader'
import { SpreadsheetBulkActionsBar } from '../videos/_components/SpreadsheetBulkActionsBar'
import type { CreateGenerationInitial } from './_components/create-generation-form'
import { CreateGenerationDrawer } from './_components/CreateGenerationDrawer'
import { DeleteGenerationDialog } from './_components/DeleteGenerationDialog'
import { GenerationDetailsDrawer } from './_components/GenerationDetailsDrawer'
import { GenerationsEmptyState } from './_components/GenerationsEmptyState'
import { GenerationsPreview } from './_components/GenerationsPreview'
import { GenerationsTable } from './_components/GenerationsTable'
import { UsageCard } from './_components/UsageCard'
import {
  AI_GENERATIONS_DEFAULT_SORT_PARAM,
  useGenerationsList,
} from './_components/use-generations-list'

const PAGE_SIZE_OPTIONS = [10, 25, 50, 100]

const isGenerationType = (value: unknown): value is AIGenerationType =>
  AI_GENERATION_TYPES.includes(value as AIGenerationType)

const optionalString = (value: unknown) =>
  typeof value === 'string' && value !== '' ? value : undefined

export function View() {
  const t = useT()
  const { projectId } = useParams({ strict: false }) as { projectId: string }
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const search = useSearch({ strict: false }) as Record<string, unknown>

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const { plan } = useOrganizationPlan(project?.teamId)
  const projectConnect = useProjectConnectDialog()

  // The API refuses generations on a plan without AI, so the page asks for
  // none then and shows the upgrade curtain instead.
  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(projectId)
  const list = useGenerationsList(projectId, supportsAI ? projectId : null)
  const { generations, hasFilters } = list

  const noWritePermission = !canWriteAIGenerations(access, features)
  const createPermissionTooltip = noWritePermission
    ? t("You don't have permission to create generations.")
    : undefined
  const showUsage = features.usageStats && canSeeUsageNav(access, features)
  // The way to Gateway shows only where its sidebar item does.
  const showGateway =
    features.gateway && canSeeGatewayProviders(access, features)

  const [filtersOpen, setFiltersOpen] = useState(false)
  const [isRefreshing, setIsRefreshing] = useState(false)
  const [selectedGenerations, setSelectedGenerations] = useState<Set<string>>(
    new Set(),
  )
  const [bulkDeleteDialogOpen, setBulkDeleteDialogOpen] = useState(false)
  const [deleteGenerationId, setDeleteGenerationId] = useState<string | null>(
    null,
  )
  const [createOpen, setCreateOpen] = useState(false)
  const [createInitial, setCreateInitial] = useState<CreateGenerationInitial>()

  // Gateway links here with `create` to open the drawer on a model or a
  // provider: the drawer opens once, then the params leave the URL.
  const createType = isGenerationType(search.create) ? search.create : null
  const createModel = optionalString(search.model)
  const createProviderId = optionalString(search.provider)
  useEffect(() => {
    if (!createType || planLoading) return
    if (supportsAI) {
      setCreateInitial({
        type: createType,
        model: createModel,
        providerId: createProviderId,
      })
      setCreateOpen(true)
    }
    navigate({
      to: '/projects/$projectId/ai',
      params: { projectId },
      search: (prev: Record<string, unknown>) => {
        const next = { ...prev }
        delete next.create
        delete next.model
        delete next.provider
        return next
      },
      replace: true,
    })
  }, [
    createType,
    createModel,
    createProviderId,
    planLoading,
    supportsAI,
    navigate,
    projectId,
  ])

  // The details drawer is linked by `generationId`. The drawer follows its
  // own state, so a row opens at once, and the URL catches up.
  const urlGenerationId = optionalString(search.generationId) ?? null
  const [openGenerationId, setOpenGenerationId] = useState<string | null>(
    urlGenerationId,
  )
  useEffect(() => {
    setOpenGenerationId(urlGenerationId)
  }, [urlGenerationId])

  const showGeneration = useCallback(
    (generationId: string | null) => {
      setOpenGenerationId(generationId)
      navigate({
        to: '/projects/$projectId/ai',
        params: { projectId },
        search: (prev: Record<string, unknown>) => {
          const next = { ...prev }
          if (generationId) next.generationId = generationId
          else delete next.generationId
          return next
        },
        replace: true,
      })
    },
    [navigate, projectId],
  )

  // Drop selections that are no longer in the visible list (page, filters, refetch).
  useEffect(() => {
    setSelectedGenerations((prev) => {
      if (prev.size === 0) return prev
      const visibleIds = new Set(
        generations.map((generation) => generation.$id),
      )
      const next = new Set<string>()
      for (const id of prev) {
        if (visibleIds.has(id)) next.add(id)
      }
      return next.size === prev.size ? prev : next
    })
  }, [generations])

  const deleteMutation = useDeleteAIGenerations(projectId)
  const refetchGenerations = list.refetch

  const handleBulkDelete = () => {
    const generationIds = Array.from(selectedGenerations)
    deleteMutation.mutate(generationIds, {
      onSuccess: () => {
        // A link to one of them must not show what is cached of it.
        for (const generationId of generationIds) {
          queryClient.removeQueries({
            queryKey: aiKeys.generation(projectId, generationId),
          })
        }
        toast.success(
          generationIds.length === 1
            ? t('Generation deleted')
            : t('{count} generations deleted').replace(
                '{count}',
                String(generationIds.length),
              ),
        )
        setSelectedGenerations(new Set())
        setBulkDeleteDialogOpen(false)
      },
      onError: (error: Error) => {
        // Some of them may be gone: show what is left.
        void refetchGenerations()
        toast.error(getErrorMessage(error) || t('Failed to delete generations'))
      },
    })
  }

  const handleDeleted = (generationId: string) => {
    setSelectedGenerations((prev) => {
      if (!prev.has(generationId)) return prev
      const next = new Set(prev)
      next.delete(generationId)
      return next
    })
  }

  const handleRefresh = async () => {
    setIsRefreshing(true)
    try {
      await refetchGenerations()
    } finally {
      setIsRefreshing(false)
    }
  }

  const toggleGeneration = (generationId: string) => {
    const next = new Set(selectedGenerations)
    if (next.has(generationId)) next.delete(generationId)
    else next.add(generationId)
    setSelectedGenerations(next)
  }

  const toggleAll = () => {
    setSelectedGenerations(
      selectedGenerations.size === generations.length
        ? new Set()
        : new Set(generations.map((generation) => generation.$id)),
    )
  }

  const openCreate = () => {
    setCreateInitial(undefined)
    setCreateOpen(true)
  }

  const showLoading = list.isLoading && generations.length === 0
  const showError = !!list.error && generations.length === 0
  const hasGenerations = list.total > 0
  const noFilterResults =
    hasFilters && list.filtersMatch && !hasGenerations && !list.isLoading
  const showsFirstRunEmptyState =
    !showLoading && !showError && !hasGenerations && !hasFilters

  const retentionLabel = formatActivityLogRetentionLabel(
    getActivityLogRetentionDaysFromPlan(plan),
  )
  const retentionDescription = hasFiniteActivityLogRetention(plan)
    ? t(
        'Your plan keeps generations for {retention}. After that they are deleted automatically. Files saved to Storage stay.',
      ).replace('{retention}', t(retentionLabel))
    : t(
        'Your plan keeps generations with no time limit. Files saved to Storage stay when a generation is deleted.',
      )

  const header = (
    <ServiceHeader
      title={t('AI')}
      fullWidthBorder
      createLabel={t('Create generation')}
      createAnalyticsAction="create-generation"
      onCreate={openCreate}
      createDisabled={noWritePermission}
      createDisabledTooltip={createPermissionTooltip}
      hideToolbar={planLoading || !supportsAI || showsFirstRunEmptyState}
      titleRightContent={
        <>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 text-[13px]"
            disabled={!projectConnect || !supportsAI}
            onClick={() => projectConnect?.openConnect('ai')}
          >
            {t('Connect')}
          </Button>
          {showGateway ? (
            <Button
              variant="outline"
              size="sm"
              className="h-8 text-[13px]"
              asChild
            >
              <Link to="/projects/$projectId/gateway" params={{ projectId }}>
                <GATEWAY_PRODUCT_ICON className="me-1.5 h-3.5 w-3.5" />
                {t('Manage providers')}
              </Link>
            </Button>
          ) : null}
        </>
      }
      filterTrigger={
        <FiltersPopover
          open={filtersOpen}
          onOpenChange={setFiltersOpen}
          columns={aiGenerationsFilterColumns}
          filterMap={list.filterMap}
          onRemoveFilter={list.removeFilter}
          onClearAll={() => {
            list.clearFilters()
            setFiltersOpen(false)
          }}
          onApplyFilter={list.applyFilter}
          resourceLabel={t('generations')}
          filterScope="ai.generations"
          onApplyQuery={list.applyQuery}
          sortBy={list.sortBy}
          sortOrder={list.sortOrder}
          onSortChange={list.changeSort}
          defaultSortParam={AI_GENERATIONS_DEFAULT_SORT_PARAM}
          onReset={list.reset}
          teamId={project?.teamId}
        />
      }
      beforeRefreshButtons={
        <LogRetentionChip
          label={retentionLabel}
          tooltipTitle={t('Generation retention')}
          tooltipDescription={retentionDescription}
        />
      }
      showRefresh
      onRefresh={() => void handleRefresh()}
      isRefreshing={isRefreshing}
    />
  )

  if (planLoading) {
    return <div className="flex flex-col">{header}</div>
  }

  if (!supportsAI) {
    return (
      <div className="flex flex-col">
        {header}
        <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
          <AIPlanGate organizationId={organizationId}>
            <GenerationsPreview projectId={projectId} />
          </AIPlanGate>
        </div>
      </div>
    )
  }

  return (
    <div className="flex flex-col">
      {header}

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        {showError ? (
          <div className="rounded-lg border border-border bg-card py-12 text-center">
            <p className="text-[13px] text-muted-foreground">
              {getErrorMessage(list.error) ||
                t('Failed to load generations. Please try again.')}
            </p>
          </div>
        ) : showLoading ? (
          <div className="rounded-lg border border-border bg-card py-12 text-center">
            <p className="text-[13px] text-muted-foreground">
              {t('Loading generations...')}
            </p>
          </div>
        ) : noFilterResults || (!hasGenerations && hasFilters) ? (
          <EmptyState
            icon={AI_PRODUCT_ICON}
            isEmpty={false}
            hasFilters={hasFilters}
            variant="card"
          />
        ) : !hasGenerations ? (
          <GenerationsEmptyState
            projectId={projectId}
            onCreate={openCreate}
            createDisabled={noWritePermission}
            createDisabledTooltip={createPermissionTooltip}
            onConnect={
              projectConnect
                ? () => projectConnect.openConnect('ai')
                : undefined
            }
            showGateway={showGateway}
          />
        ) : (
          <>
            <GenerationsTable
              projectId={projectId}
              generations={generations}
              selectedGenerationIds={selectedGenerations}
              onToggleGeneration={toggleGeneration}
              onToggleAll={toggleAll}
              activeGenerationId={openGenerationId}
              onOpenGeneration={showGeneration}
              onDeleteGeneration={setDeleteGenerationId}
              deleteDisabled={noWritePermission}
            />
            <Pagination
              currentPage={list.page}
              totalItems={list.total}
              pageSize={list.pageSize}
              pageSizeOptions={PAGE_SIZE_OPTIONS}
              onPageChange={(page) => {
                setSelectedGenerations(new Set())
                list.goToPage(page)
              }}
              onPageSizeChange={(size) => {
                setSelectedGenerations(new Set())
                list.changePageSize(size)
              }}
              itemLabel={t('generations')}
            />
            {/* Below the list, so the filters stay next to the rows they filter. */}
            {showUsage ? (
              <div className="mt-6">
                <UsageCard projectId={projectId} />
              </div>
            ) : null}
          </>
        )}

        {noWritePermission ? null : (
          <SpreadsheetBulkActionsBar
            selectedCount={selectedGenerations.size}
            selectionBadge={
              selectedGenerations.size === 1
                ? t('1 generation selected')
                : t('{count} generations selected').replace(
                    '{count}',
                    String(selectedGenerations.size),
                  )
            }
            onClearSelection={() => setSelectedGenerations(new Set())}
            deleteDialogOpen={bulkDeleteDialogOpen}
            onDeleteDialogOpenChange={setBulkDeleteDialogOpen}
            deleteDialogTitle={
              selectedGenerations.size === 1
                ? t('Delete generation')
                : t('Delete generations')
            }
            deleteDialogDescription={
              selectedGenerations.size === 1
                ? t(
                    'Are you sure you want to delete this generation? This action cannot be undone. A file it saved to Storage stays in its bucket.',
                  )
                : t(
                    'Are you sure you want to delete {count} generations? This action cannot be undone. Files saved to Storage stay in their buckets.',
                  ).replace('{count}', String(selectedGenerations.size))
            }
            onConfirmDelete={handleBulkDelete}
            isDeleting={deleteMutation.isPending}
          />
        )}
      </div>

      <DeleteGenerationDialog
        projectId={projectId}
        generationId={deleteGenerationId}
        onOpenChange={(open) => {
          if (!open) setDeleteGenerationId(null)
        }}
        onDeleted={handleDeleted}
      />

      <GenerationDetailsDrawer
        open={openGenerationId !== null}
        onOpenChange={(open) => {
          if (!open) showGeneration(null)
        }}
        projectId={projectId}
        generationId={openGenerationId}
        listedGeneration={
          generations.find(
            (generation) => generation.$id === openGenerationId,
          ) ?? null
        }
        onDeleted={handleDeleted}
        deleteDisabled={noWritePermission}
        deleteDisabledTooltip={t(
          "You don't have permission to delete generations.",
        )}
      />

      <CreateGenerationDrawer
        open={createOpen}
        onOpenChange={setCreateOpen}
        projectId={projectId}
        initial={createInitial}
        onOpenGeneration={(generationId) => {
          setCreateOpen(false)
          showGeneration(generationId)
        }}
      />
    </div>
  )
}
