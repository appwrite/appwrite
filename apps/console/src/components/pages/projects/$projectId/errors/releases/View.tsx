import { useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { useQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { ExternalLink, Pencil, Tag, Trash2 } from 'lucide-react'
import {
  releasesQueryOptions,
  useDeleteRelease,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { canWriteErrors } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Pagination } from '@/components/global/shared/Pagination'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { Badge } from '@/components/ui/badge'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import { useT } from '@/lib/i18n/translate'
import { ServiceHeader } from '../../shared/ServiceHeader'
import { errorsTabs } from '../_components/errors-tabs'
import { ReleaseDrawer } from './ReleaseDrawer'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

/** The versions your apps ship, so issues can be resolved in one. */
export function View({
  projectId,
  page,
  limit,
  onPageChange,
  onPageSizeChange,
}: {
  projectId: string
  /** 1-indexed, as the link names it. */
  page: number
  limit: number
  onPageChange: (page: number) => void
  onPageSizeChange: (limit: number) => void
}) {
  const t = useT()
  const { data, isLoading, refetch, isRefetching } = useQuery(
    releasesQueryOptions(projectId, page - 1, limit),
  )
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteErrors(access, features)
  const remove = useDeleteRelease(projectId)
  // `undefined` keeps the drawer closed; `null` opens it to create one.
  const [editing, setEditing] = useState<Models.ErrorRelease | null>()
  const [deleting, setDeleting] = useState<Models.ErrorRelease | null>(null)
  const releases = data?.releases ?? []

  const deleteRelease = () => {
    if (!deleting) return
    remove.mutate(deleting.$id, {
      onSuccess: () => {
        toast.success(t('Release deleted'))
        setDeleting(null)
        // The last release of a later page goes back a page, not to the empty state.
        if (releases.length === 1 && page > 1) onPageChange(page - 1)
      },
      onError: (error) => toast.error(getErrorMessage(error)),
    })
  }

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={t('Errors')}
        tabs={errorsTabs(t, projectId)}
        activeTab="releases"
        createLabel={t('Create release')}
        onCreate={() => setEditing(null)}
        createDisabled={!canWrite}
        createDisabledTooltip={
          canWrite
            ? undefined
            : t("You don't have permission to manage releases.")
        }
        showRefresh
        onRefresh={() => void refetch()}
        isRefreshing={isRefetching}
        fullWidthBorder
      />

      <div className="mx-auto w-full max-w-7xl flex-1 space-y-4 px-4 pb-6 pt-5 sm:px-6">
        {isLoading && releases.length === 0 ? null : releases.length > 0 ? (
          <>
            <div className="rounded-lg border border-border bg-card overflow-hidden">
              <Table>
                <TableHeader>
                  <TableRow className="hover:bg-transparent border-b border-border">
                    <TableHead className={HEAD_CLASS}>{t('Version')}</TableHead>
                    <TableHead className={HEAD_CLASS}>
                      {t('Environment')}
                    </TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Status')}</TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Commit')}</TableHead>
                    <TableHead className={HEAD_CLASS}>
                      {t('Released')}
                    </TableHead>
                    <TableHead className={`${HEAD_CLASS} w-[64px]`} />
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {releases.map((release) => (
                    <TableRow key={release.$id}>
                      <TableCell className="px-4 py-3">
                        <div className="flex items-center gap-1.5">
                          <span className="font-mono text-[13px] text-foreground">
                            {release.version}
                          </span>
                          {release.url ? (
                            <a
                              href={release.url}
                              target="_blank"
                              rel="noopener noreferrer"
                              aria-label={t('Open release link')}
                              className="text-muted-foreground hover:text-foreground"
                            >
                              <ExternalLink className="h-3.5 w-3.5" />
                            </a>
                          ) : null}
                        </div>
                      </TableCell>
                      <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                        {release.environment || '-'}
                      </TableCell>
                      <TableCell className="px-4 py-3">
                        <Badge
                          variant={
                            release.status === 'archived'
                              ? 'inactive'
                              : 'success'
                          }
                        >
                          {release.status === 'archived'
                            ? t('Archived')
                            : t('Active')}
                        </Badge>
                      </TableCell>
                      <TableCell className="px-4 py-3 font-mono text-[12px] text-muted-foreground">
                        {release.commit ? release.commit.slice(0, 12) : '-'}
                      </TableCell>
                      <TableCell className="px-4 py-3">
                        <DateTooltip
                          date={release.dateReleased || release.$createdAt}
                          className="text-[13px] text-muted-foreground"
                        />
                      </TableCell>
                      <TableCell className="px-4 py-3 text-right">
                        {canWrite ? (
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <RowActionsMenuTrigger />
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end" className="w-44">
                              <DropdownMenuItem
                                onClick={() =>
                                  openDialogAfterOverlayCloses(() =>
                                    setEditing(release),
                                  )
                                }
                              >
                                <MenuItemContent icon={Pencil}>
                                  {t('Update')}
                                </MenuItemContent>
                              </DropdownMenuItem>
                              <DropdownMenuSeparator />
                              <DropdownMenuItem
                                onClick={() =>
                                  openDialogAfterOverlayCloses(() =>
                                    setDeleting(release),
                                  )
                                }
                              >
                                <MenuItemContent icon={Trash2}>
                                  {t('Delete')}
                                </MenuItemContent>
                              </DropdownMenuItem>
                            </DropdownMenuContent>
                          </DropdownMenu>
                        ) : null}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
            <Pagination
              currentPage={page}
              totalItems={data?.total ?? 0}
              pageSize={limit}
              onPageChange={onPageChange}
              onPageSizeChange={onPageSizeChange}
              itemLabel={t('releases')}
            />
          </>
        ) : (
          <EmptyState
            icon={Tag}
            title={t('No releases yet')}
            description={t(
              'Create a release for each version you ship, so issues can be resolved in it.',
            )}
            variant="card"
          />
        )}
      </div>

      <ReleaseDrawer
        projectId={projectId}
        open={editing !== undefined}
        release={editing ?? null}
        onOpenChange={(open) => {
          if (!open) setEditing(undefined)
        }}
      />

      <ConfirmActionDialog
        open={!!deleting}
        onOpenChange={(open) => {
          if (!open) setDeleting(null)
        }}
        title={t('Delete release')}
        description={t(
          'Error events that name this release keep it. This action cannot be undone.',
        )}
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={deleteRelease}
        isConfirming={remove.isPending}
      />
    </div>
  )
}
