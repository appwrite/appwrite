import { useMemo, useState } from 'react'
import { Link, useNavigate, useParams } from '@tanstack/react-router'
import { DistributionPlatform } from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import { AlertCircle, ArrowLeft, Store, Trash2, Upload } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useSyncStateFromServer } from '@/hooks/use-sync-state-from-server'
import { canWriteDistributionApp } from '@/lib/console-access-checks'
import {
  AI_GENERATED_STATE_LABELS,
  listingDraft,
  listingFields,
  listingScreenshots,
  listingUpdate,
  screenshotGroups,
  screenshotSetLabel,
  type ListingScreenshot,
} from '@/lib/distribution/listings'
import { useT } from '@/lib/i18n/translate'
import {
  useDistributionListing,
  useOrganizationScopes,
  useProject,
  useUpdateDistributionListing,
} from '@/lib/react-query/hooks'
import { formatBinaryBytes } from '@/lib/utils/byte-display-unit'
import {
  getErrorMessage,
  isAppwriteHttpStatus,
} from '@/lib/utils/error-formatting'
import { DisabledReasonTooltip } from '../../../_components/DisabledReasonTooltip'
import { PlatformIcon, platformLabel } from '../../../_components/platform'
import { DeleteListing } from '../_components/DeleteListing'
import { DeleteScreenshot } from '../_components/DeleteScreenshot'
import { ListingFields } from '../_components/ListingFields'
import { UploadScreenshot } from '../_components/UploadScreenshot'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

export type ListingInitialData = {
  listing: Models.DistributionListing
}

type ViewProps = {
  initialData?: ListingInitialData
}

export function View({ initialData }: ViewProps = {}) {
  const t = useT()
  const navigate = useNavigate()
  const {
    projectId = '',
    appId = '',
    listingId = '',
  } = useParams({ strict: false })
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteDistributionApp(access, features)

  const {
    data: listingFromHook,
    isLoading,
    isFetching,
    error,
    refetch,
  } = useDistributionListing(projectId, appId, listingId)
  const listing = listingFromHook ?? initialData?.listing

  const [uploading, setUploading] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [deletingScreenshot, setDeletingScreenshot] =
    useState<ListingScreenshot | null>(null)

  const backToListings = (
    <Button
      variant="ghost"
      size="sm"
      asChild
      className="h-8 gap-1.5 px-2 text-[13px] text-muted-foreground"
    >
      <Link
        to="/projects/$projectId/distribution/$appId/listings"
        params={{ projectId, appId }}
      >
        <ArrowLeft className="h-4 w-4 rtl:rotate-180" />
        {t('Back to listings')}
      </Link>
    </Button>
  )

  if (!listing) {
    if (isLoading) return null
    const missing = !error || isAppwriteHttpStatus(error, 404)
    return (
      <div className="mx-auto w-full max-w-7xl flex-1 px-4 py-4 sm:px-6 sm:py-6">
        {missing ? (
          <EmptyState
            icon={Store}
            title={t('Listing not found')}
            description={t('This listing does not exist or has been deleted.')}
            variant="card"
            action={backToListings}
          />
        ) : (
          <EmptyState
            icon={AlertCircle}
            title={t('Could not load this listing')}
            description={getErrorMessage(
              error,
              t('Something went wrong. Please try again.'),
            )}
            variant="card"
            action={
              <div className="flex items-center gap-2">
                {backToListings}
                <Button
                  size="sm"
                  disabled={isFetching}
                  onClick={() => void refetch()}
                >
                  {t('Try again')}
                </Button>
              </div>
            }
          />
        )}
      </div>
    )
  }

  const writeReason = canWrite
    ? null
    : t("You don't have permission to update listings.")

  return (
    <div className="mx-auto w-full max-w-7xl flex-1 space-y-6 px-4 py-4 sm:px-6 sm:py-6">
      <div className="-ms-2">{backToListings}</div>

      <section
        className="rounded-xl border border-border bg-card/50 overflow-hidden"
        data-testid="listing-summary"
      >
        <div className="space-y-2 px-6 py-4">
          <div className="flex flex-wrap items-center gap-2">
            <PlatformIcon
              platform={listing.platform}
              className="text-muted-foreground"
            />
            <h2 className="text-[18px] font-semibold text-foreground">
              {platformLabel(listing.platform)}
            </h2>
            <span
              className="font-mono text-[15px] text-muted-foreground"
              dir="ltr"
            >
              {listing.locale}
            </span>
            <Badge variant="info" className="text-[10px] shrink-0">
              {t('Revision')} {listing.revision}
            </Badge>
            <CopyableId id={listing.$id} size="xs" className="shrink-0" />
          </div>
          <dl className="flex flex-wrap gap-x-6 gap-y-1 text-[12px]">
            <div className="flex gap-1.5">
              <dt className="text-muted-foreground">{t('Created')}</dt>
              <dd>
                <DateTooltip date={listing.$createdAt} />
              </dd>
            </div>
            <div className="flex gap-1.5">
              <dt className="text-muted-foreground">{t('Updated')}</dt>
              <dd>
                <DateTooltip date={listing.$updatedAt} />
              </dd>
            </div>
          </dl>
        </div>
      </section>

      <ListingTextCard
        projectId={projectId}
        listing={listing}
        canWrite={canWrite}
        writeReason={writeReason}
      />

      <section
        className="rounded-xl border border-border bg-card/50 overflow-hidden"
        data-testid="listing-screenshots"
      >
        <div className="flex flex-col gap-3 px-6 py-4 sm:flex-row sm:items-start sm:justify-between">
          <div>
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Screenshots')}
            </h3>
            <p className="text-[13px] text-muted-foreground mt-2">
              {listing.platform === DistributionPlatform.Android
                ? t(
                    'Images for each Google Play image type. The app icon, feature graphic and TV banner hold one image each.',
                  )
                : t(
                    'Images for each App Store Connect placement group, in the order they are shown.',
                  )}
            </p>
          </div>
          <DisabledReasonTooltip reason={writeReason}>
            <Button
              variant="outline"
              size="sm"
              className="h-9 gap-1.5 text-[13px]"
              disabled={!canWrite}
              onClick={() => setUploading(true)}
            >
              <Upload className="h-3.5 w-3.5" />
              {t('Upload screenshot')}
            </Button>
          </DisabledReasonTooltip>
        </div>
        <div className="border-t border-border" />
        <ScreenshotGroups
          listing={listing}
          canWrite={canWrite}
          onDelete={setDeletingScreenshot}
        />
      </section>

      <section
        className="rounded-xl border border-destructive/50 bg-card/50 overflow-hidden"
        data-testid="listing-delete"
      >
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Delete listing')}
          </h3>
        </div>
        <div className="border-t border-destructive/20" />
        <div className="px-6 py-4">
          <p className="text-[13px] text-muted-foreground">
            {t(
              'Permanently delete this listing with its text and screenshots. Releases that already copied it and text already in the stores stay. This action cannot be undone.',
            )}
          </p>
        </div>
        <div className="px-6 py-4 border-t border-destructive/20 bg-destructive/5">
          <DisabledReasonTooltip reason={writeReason}>
            <Button
              variant="destructive"
              size="sm"
              className="h-9 text-[13px]"
              disabled={!canWrite}
              onClick={() => setDeleting(true)}
            >
              <Trash2 className="me-1.5 h-4 w-4" />
              {t('Delete listing')}
            </Button>
          </DisabledReasonTooltip>
        </div>
      </section>

      {canWrite ? (
        <UploadScreenshot
          projectId={projectId}
          listing={listing}
          open={uploading}
          onOpenChange={setUploading}
        />
      ) : null}
      <DeleteScreenshot
        projectId={projectId}
        appId={listing.appId}
        listingId={listing.$id}
        screenshot={deletingScreenshot}
        onOpenChange={(open) => {
          if (!open) setDeletingScreenshot(null)
        }}
      />
      <DeleteListing
        projectId={projectId}
        listing={deleting ? listing : null}
        onOpenChange={setDeleting}
        onDeleted={() =>
          void navigate({
            to: '/projects/$projectId/distribution/$appId/listings',
            params: { projectId, appId },
          })
        }
      />
    </div>
  )
}

function ListingTextCard({
  projectId,
  listing,
  canWrite,
  writeReason,
}: {
  projectId: string
  listing: Models.DistributionListing
  canWrite: boolean
  writeReason: string | null
}) {
  const t = useT()
  const updateListing = useUpdateDistributionListing(projectId)
  const current = useMemo(() => listingFields(listing), [listing])
  const [draft, setDraft] = useSyncStateFromServer(
    listingDraft(listing.platform, current),
  )
  const update = listingUpdate(listing.platform, current, draft)

  const handleUpdate = () => {
    updateListing.mutate(
      { appId: listing.appId, listingId: listing.$id, fields: update.fields },
      {
        onSuccess: () => toast.success(t('Listing updated')),
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to update listing'))),
      },
    )
  }

  return (
    <section
      className="rounded-xl border border-border bg-card/50 overflow-hidden"
      data-testid="listing-text"
    >
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Store text')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            'The text of the store page. A field left empty is removed from the listing, and the store keeps the text it already has for it.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <div className="max-w-2xl">
          <ListingFields
            id="listing"
            platform={listing.platform}
            draft={draft}
            onChange={setDraft}
            disabled={!canWrite || updateListing.isPending}
          />
        </div>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReasonTooltip reason={writeReason}>
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={
              !canWrite ||
              update.changed.length === 0 ||
              updateListing.isPending
            }
            onClick={handleUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReasonTooltip>
      </div>
    </section>
  )
}

function ScreenshotGroups({
  listing,
  canWrite,
  onDelete,
}: {
  listing: Models.DistributionListing
  canWrite: boolean
  onDelete: (screenshot: ListingScreenshot) => void
}) {
  const t = useT()
  const groups = screenshotGroups(listing.platform, listingScreenshots(listing))
  const android = listing.platform === DistributionPlatform.Android

  if (groups.length === 0) {
    return (
      <p className="px-6 py-4 text-[13px] text-muted-foreground">
        {t('No screenshots yet.')}
      </p>
    )
  }

  return (
    <div className="divide-y divide-border">
      {groups.map((group) => (
        <div key={group.set} data-testid={`screenshot-set-${group.set}`}>
          <div className="flex items-center gap-2 px-6 pt-4 pb-1">
            <h4 className="text-[13px] font-semibold text-foreground">
              {t(screenshotSetLabel(group.set))}
            </h4>
            <span className="text-[12px] tabular-nums text-muted-foreground">
              {group.screenshots.length}
            </span>
          </div>
          <Table>
            <TableHeader>
              <TableRow className="hover:bg-transparent border-b border-border">
                <TableHead className={`${HEAD_CLASS} ps-6`}>
                  {t('Screenshot ID')}
                </TableHead>
                <TableHead className={HEAD_CLASS}>{t('Dimensions')}</TableHead>
                <TableHead className={HEAD_CLASS}>{t('Size')}</TableHead>
                {android ? (
                  <TableHead className={HEAD_CLASS}>
                    {t('AI-generated')}
                  </TableHead>
                ) : null}
                <TableHead className={`${HEAD_CLASS} pe-6 text-end w-[80px]`} />
              </TableRow>
            </TableHeader>
            <TableBody>
              {group.screenshots.map((screenshot) => (
                <TableRow
                  key={screenshot.$id}
                  data-testid={`screenshot-${screenshot.$id}`}
                >
                  <TableCell className="px-4 py-3 ps-6">
                    <span className="font-mono text-[13px]" dir="ltr">
                      {screenshot.$id}
                    </span>
                  </TableCell>
                  <TableCell className="px-4 py-3">
                    <span className="text-[13px] tabular-nums" dir="ltr">
                      {screenshot.width} x {screenshot.height}
                    </span>
                  </TableCell>
                  <TableCell className="px-4 py-3">
                    <span className="text-[13px] tabular-nums">
                      {formatBinaryBytes(screenshot.size)}
                    </span>
                  </TableCell>
                  {android ? (
                    <TableCell className="px-4 py-3">
                      <span className="text-[13px]">
                        {screenshot.aiGeneratedState
                          ? AI_GENERATED_STATE_LABELS[
                              screenshot.aiGeneratedState
                            ]
                            ? t(
                                AI_GENERATED_STATE_LABELS[
                                  screenshot.aiGeneratedState
                                ],
                              )
                            : screenshot.aiGeneratedState
                          : '-'}
                      </span>
                    </TableCell>
                  ) : null}
                  <TableCell className="px-4 py-3 pe-6 text-end">
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <span className="inline-flex" tabIndex={-1}>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-8 w-8 p-0 text-muted-foreground hover:text-foreground"
                            disabled={!canWrite}
                            onClick={() => onDelete(screenshot)}
                            aria-label={`${t('Delete screenshot')} ${screenshot.$id}`}
                          >
                            <Trash2 className="h-4 w-4" />
                          </Button>
                        </span>
                      </TooltipTrigger>
                      <TooltipContent>
                        {canWrite
                          ? t('Delete screenshot')
                          : t("You don't have permission to update listings.")}
                      </TooltipContent>
                    </Tooltip>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      ))}
    </div>
  )
}
