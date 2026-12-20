import { useEffect, useMemo, useState } from 'react'
import { useParams } from '@tanstack/react-router'
import { DistributionPlatform } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import { AlertCircle, Loader2, Plus, Store } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { canWriteDistributionApp } from '@/lib/console-access-checks'
import { pageAfterEmptyResult } from '@/lib/distribution/paging'
import { useT } from '@/lib/i18n/translate'
import {
  DEFAULT_PAGE_SIZE,
  useDistributionListings,
  useDistributionTargets,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { DisabledReasonTooltip } from '../../_components/DisabledReasonTooltip'
import { CreateListing } from './_components/CreateListing'
import { DeleteListing } from './_components/DeleteListing'
import { ListingsTable } from './_components/ListingsTable'

export function View() {
  const t = useT()
  const { projectId = '', appId = '' } = useParams({ strict: false })
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteDistributionApp(access, features)
  const { targets, isLoading: targetsLoading } = useDistributionTargets(
    projectId,
    appId,
  )
  const platforms = useMemo(
    () =>
      Object.values(DistributionPlatform).filter((platform) =>
        targets.some((target) => target.platform === platform),
      ),
    [targets],
  )

  const [requestedPage, setRequestedPage] = useState(1)
  const [displayedPage, setDisplayedPage] = useState(1)
  const [pageSize, setPageSize] = useState(DEFAULT_PAGE_SIZE)
  const [creating, setCreating] = useState(false)
  const [deleting, setDeleting] = useState<Models.DistributionListing | null>(
    null,
  )

  const {
    listings,
    total,
    isLoading,
    isFetching,
    isPlaceholderData,
    error,
    refetch,
  } = useDistributionListings(projectId, appId, requestedPage - 1, pageSize)

  const settled = !isLoading && !isFetching && !isPlaceholderData && !error
  const clampedPage =
    settled && listings.length === 0
      ? pageAfterEmptyResult(requestedPage, total, pageSize)
      : null

  useEffect(() => {
    if (clampedPage !== null) setRequestedPage(clampedPage)
  }, [clampedPage])

  useEffect(() => {
    if (!isFetching && !isPlaceholderData) setDisplayedPage(requestedPage)
  }, [isFetching, isPlaceholderData, requestedPage])

  const loading =
    listings.length === 0 &&
    (isLoading || isPlaceholderData || clampedPage !== null)
  const empty = !loading && !error && listings.length === 0

  const createReason = !canWrite
    ? t("You don't have permission to create listings.")
    : !targetsLoading && platforms.length === 0
      ? t('Add a target to create a listing for its platform.')
      : null

  const createButton = (
    <DisabledReasonTooltip reason={createReason}>
      <Button
        size="sm"
        className="h-9 gap-1.5 text-[13px]"
        disabled={createReason !== null || targetsLoading}
        onClick={() => setCreating(true)}
      >
        <Plus className="h-4 w-4" />
        {t('Create listing')}
      </Button>
    </DisabledReasonTooltip>
  )

  return (
    <div className="mx-auto w-full max-w-7xl flex-1 space-y-4 px-4 py-4 sm:px-6 sm:py-6">
      {empty ? null : (
        <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
          <p className="text-[13px] text-muted-foreground">
            {t(
              'Store page text and screenshots per platform and locale. A release copies them at its first production submission.',
            )}
          </p>
          {createButton}
        </div>
      )}
      {loading ? (
        <div className="flex h-64 items-center justify-center">
          <Loader2 className="h-6 w-6 animate-spin text-muted-foreground" />
        </div>
      ) : error && listings.length === 0 ? (
        <EmptyState
          icon={AlertCircle}
          title={t('Failed to load listings')}
          description={getErrorMessage(error)}
          variant="card"
          iconSize="md"
          action={
            <Button variant="outline" size="sm" onClick={() => void refetch()}>
              {t('Try again')}
            </Button>
          }
        />
      ) : empty ? (
        <EmptyState
          icon={Store}
          title={t('No listings yet')}
          description={t(
            'Create a listing to manage the store page text and screenshots of a platform in one locale.',
          )}
          action={createButton}
          variant="card"
        />
      ) : (
        <>
          <ListingsTable
            projectId={projectId}
            appId={appId}
            listings={listings}
            canWrite={canWrite}
            onDelete={setDeleting}
          />
          <Pagination
            currentPage={displayedPage}
            totalItems={total}
            pageSize={pageSize}
            onPageChange={setRequestedPage}
            onPageSizeChange={(size) => {
              setPageSize(size)
              setRequestedPage(1)
              setDisplayedPage(1)
            }}
            itemLabel={t('listings')}
          />
        </>
      )}
      {canWrite && platforms.length > 0 ? (
        <CreateListing
          open={creating}
          onOpenChange={setCreating}
          projectId={projectId}
          appId={appId}
          platforms={platforms}
        />
      ) : null}
      <DeleteListing
        projectId={projectId}
        listing={deleting}
        onOpenChange={(open) => {
          if (!open) setDeleting(null)
        }}
      />
    </div>
  )
}
