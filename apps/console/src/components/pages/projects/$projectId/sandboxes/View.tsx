import { useEffect, useState } from 'react'
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router'
import { ID } from '@appwrite.io/console'
import { Copy, Play, Square, SquareTerminal, Trash2 } from 'lucide-react'
import { SANDBOXES_PRODUCT_ICON } from '@/lib/sandboxes/product-icon'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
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
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { Pagination } from '@/components/global/shared/Pagination'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import type { Sandbox } from '@/lib/appwrite/sandboxes'
import { canWriteSandboxes } from '@/lib/console-access-checks'
import {
  useCreateSandbox,
  useDeleteSandbox,
  useOrganizationScopes,
  useProject,
  useSandboxes,
  useUpdateSandboxStatus,
  type SandboxFilter,
} from '@/lib/react-query/hooks'
import { DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import { useT } from '@/lib/i18n/translate'
import { formatDecimalBytes } from '@/lib/utils/byte-display-unit'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { ServiceHeader } from '../shared/ServiceHeader'
import {
  CreateSandbox,
  SANDBOX_IMAGES,
  SANDBOX_SPECIFICATIONS,
  type CreateSandboxData,
} from './CreateSandbox'
import { ImageAvatar } from './ImageAvatar'
import { SandboxStatusBadge } from './SandboxStatusBadge'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

export function imageName(image: string): string {
  return SANDBOX_IMAGES.find((option) => option.id === image)?.name ?? image
}

export function specificationName(specification: string): string {
  return (
    SANDBOX_SPECIFICATIONS.find((option) => option.id === specification)
      ?.label ?? specification
  )
}

const FILTERS: SandboxFilter[] = ['all', 'running', 'stopped', 'failed']

export function View() {
  const t = useT()
  const navigate = useNavigate()
  const { projectId } = useParams({ strict: false }) as { projectId: string }

  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const canWrite = canWriteSandboxes(access, features)
  const writeTooltip = canWrite
    ? undefined
    : t("You don't have permission to create sandboxes.")

  // Keep the current page visible until the next one has loaded.
  const [filter, setFilter] = useState<SandboxFilter>('all')
  const [pageSize, setPageSize] = useState(DEFAULT_PAGE_SIZE)
  const [requestedPage, setRequestedPage] = useState(1)
  const [displayedPage, setDisplayedPage] = useState(1)
  const { isFetching } = useSandboxes(
    projectId,
    requestedPage - 1,
    pageSize,
    filter,
  )
  const { sandboxes, total } = useSandboxes(
    projectId,
    displayedPage - 1,
    pageSize,
    filter,
  )
  const filterLabels: Record<SandboxFilter, string> = {
    all: t('All'),
    running: t('Running'),
    stopped: t('Stopped'),
    failed: t('Failed'),
  }
  const openSandbox = (sandbox: Sandbox) =>
    navigate({
      to: '/projects/$projectId/sandboxes/$sandboxId',
      params: { projectId, sandboxId: sandbox.$id },
    })
  useEffect(() => {
    if (!isFetching && requestedPage !== displayedPage) {
      setDisplayedPage(requestedPage)
    }
  }, [isFetching, requestedPage, displayedPage])
  // Deleting the last sandbox on a later page empties it: step back to the last page that has rows.
  useEffect(() => {
    if (
      sandboxes.length === 0 &&
      total > 0 &&
      displayedPage > 1 &&
      requestedPage === displayedPage
    ) {
      setRequestedPage(Math.max(1, Math.ceil(total / pageSize)))
    }
  }, [sandboxes.length, total, displayedPage, requestedPage, pageSize])

  const [createOpen, setCreateOpen] = useState(false)
  const search = useSearch({ strict: false }) as { create?: string }
  // `?create=sandbox` opens the dialog once, then leaves the URL
  useEffect(() => {
    if (search.create !== 'sandbox') return
    setCreateOpen(true)
    navigate({
      to: '/projects/$projectId/sandboxes',
      params: { projectId },
      search: {},
      replace: true,
    })
  }, [search.create, navigate, projectId])
  const [deleteTarget, setDeleteTarget] = useState<Sandbox | null>(null)
  const createMutation = useCreateSandbox(projectId)
  const deleteMutation = useDeleteSandbox(projectId)
  const [stopTarget, setStopTarget] = useState<Sandbox | null>(null)
  const statusMutation = useUpdateSandboxStatus(projectId)

  const handleCreate = async (data: CreateSandboxData) => {
    try {
      const sandbox = await createMutation.mutateAsync({
        sandboxId: data.sandboxId || ID.unique(),
        specification: data.specification,
        variables:
          Object.keys(data.variables).length > 0 ? data.variables : undefined,
      })
      setCreateOpen(false)
      toast.success(t('Sandbox created'))
      navigate({
        to: '/projects/$projectId/sandboxes/$sandboxId',
        params: { projectId, sandboxId: sandbox.$id },
      })
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const handleDelete = async () => {
    if (!deleteTarget) return
    try {
      await deleteMutation.mutateAsync(deleteTarget.$id)
      toast.success(t('Sandbox deleted'))
      setDeleteTarget(null)
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const handleStatus = async (
    sandbox: Sandbox,
    status: 'stopped' | 'ready',
  ) => {
    try {
      await statusMutation.mutateAsync({ sandboxId: sandbox.$id, status })
      toast.success(
        status === 'stopped' ? t('Sandbox stopped') : t('Sandbox started'),
      )
      setStopTarget(null)
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  return (
    <div className="flex flex-col">
      <ServiceHeader
        title={t('Sandboxes')}
        fullWidthBorder
        createLabel={t('Create sandbox')}
        onCreate={() => setCreateOpen(true)}
        createDisabled={!canWrite}
        createDisabledTooltip={writeTooltip}
        tabs={FILTERS.map((id) => ({ id, label: filterLabels[id] }))}
        activeTab={filter}
        onTabChange={(tab) => {
          setFilter(tab as SandboxFilter)
          setRequestedPage(1)
          setDisplayedPage(1)
        }}
      />

      <div className="mx-auto w-full max-w-7xl flex-1 px-4 pb-4 sm:px-6 sm:pb-6">
        {sandboxes.length === 0 && filter !== 'all' ? (
          <EmptyState
            icon={SANDBOXES_PRODUCT_ICON}
            variant="card"
            title={t('No sandboxes match this filter')}
            description={t('Pick another status to see the rest.')}
          />
        ) : sandboxes.length > 0 ? (
          <>
            <div className="rounded-lg border border-border bg-card overflow-hidden">
              <Table>
                <TableHeader>
                  <TableRow className="hover:bg-transparent border-b border-border">
                    <TableHead className={HEAD_CLASS}>{t('Sandbox')}</TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Status')}</TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Size')}</TableHead>
                    <TableHead className={HEAD_CLASS}>{t('Created')}</TableHead>
                    <TableHead className={`${HEAD_CLASS} text-end w-[160px]`} />
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {sandboxes.map((sandbox) => (
                    <TableRow
                      key={sandbox.$id}
                      className="cursor-pointer transition-colors border-b border-border/50 hover:bg-muted/30"
                      onClick={(event) => {
                        const target = event.target as HTMLElement
                        if (target.closest('a, button, [role="menuitem"]')) {
                          return
                        }
                        openSandbox(sandbox)
                      }}
                    >
                      <TableCell className="px-4 py-3">
                        <Link
                          to="/projects/$projectId/sandboxes/$sandboxId"
                          params={{ projectId, sandboxId: sandbox.$id }}
                          className="flex min-w-0 items-center gap-3"
                        >
                          <ImageAvatar image={sandbox.image} />
                          <span className="flex min-w-0 flex-col">
                            <span className="truncate font-mono text-[13px] font-medium text-foreground">
                              {sandbox.$id}
                            </span>
                            <span className="truncate text-[12px] text-muted-foreground">
                              {imageName(sandbox.image)}
                            </span>
                          </span>
                        </Link>
                      </TableCell>
                      <TableCell className="px-4 py-3">
                        <span className="flex items-center gap-2">
                          <SandboxStatusBadge status={sandbox.status} />
                          {sandbox.status === 'stopped' &&
                            sandbox.storage > 0 && (
                              <span className="text-[12px] text-muted-foreground">
                                {t('Saved files')}:{' '}
                                {formatDecimalBytes(sandbox.storage)}
                              </span>
                            )}
                        </span>
                      </TableCell>
                      <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                        {specificationName(sandbox.specification)}
                      </TableCell>
                      <TableCell className="px-4 py-3">
                        <DateTooltip
                          date={sandbox.$createdAt}
                          className="text-[12px] text-muted-foreground font-mono"
                        />
                      </TableCell>
                      <TableCell className="px-4 py-3 text-end">
                        <span className="inline-flex items-center gap-1.5">
                          {sandbox.status === 'stopped' ? (
                            <Button
                              variant="outline"
                              size="sm"
                              className="h-8 text-[13px]"
                              disabled={!canWrite || statusMutation.isPending}
                              title={writeTooltip}
                              onClick={() =>
                                void handleStatus(sandbox, 'ready')
                              }
                            >
                              <Play className="h-3.5 w-3.5 me-1.5" />
                              {t('Start')}
                            </Button>
                          ) : sandbox.status !== 'failed' &&
                            sandbox.status !== 'deleting' ? (
                            <Button
                              variant="outline"
                              size="sm"
                              className="h-8 text-[13px]"
                              onClick={() => openSandbox(sandbox)}
                            >
                              <SquareTerminal className="h-3.5 w-3.5 me-1.5" />
                              {t('Open')}
                            </Button>
                          ) : null}
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <RowActionsMenuTrigger />
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end">
                              <DropdownMenuItem
                                onClick={() => {
                                  void navigator.clipboard.writeText(
                                    sandbox.$id,
                                  )
                                  toast.success(t('Copied to clipboard'))
                                }}
                              >
                                <MenuItemContent icon={Copy}>
                                  {t('Copy ID')}
                                </MenuItemContent>
                              </DropdownMenuItem>
                              {sandbox.status === 'ready' && (
                                <DropdownMenuItem
                                  disabled={!canWrite}
                                  onClick={() => setStopTarget(sandbox)}
                                >
                                  <MenuItemContent icon={Square}>
                                    {t('Stop')}
                                  </MenuItemContent>
                                </DropdownMenuItem>
                              )}
                              {sandbox.status === 'stopped' && (
                                <DropdownMenuItem
                                  disabled={
                                    !canWrite || statusMutation.isPending
                                  }
                                  onClick={() =>
                                    void handleStatus(sandbox, 'ready')
                                  }
                                >
                                  <MenuItemContent icon={Play}>
                                    {t('Start')}
                                  </MenuItemContent>
                                </DropdownMenuItem>
                              )}
                              <DropdownMenuItem
                                disabled={!canWrite}
                                onClick={() => setDeleteTarget(sandbox)}
                              >
                                <MenuItemContent icon={Trash2}>
                                  {t('Delete')}
                                </MenuItemContent>
                              </DropdownMenuItem>
                            </DropdownMenuContent>
                          </DropdownMenu>
                        </span>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
            <Pagination
              currentPage={displayedPage}
              totalItems={total}
              pageSize={pageSize}
              pageSizeOptions={[10, 25, 50, 100]}
              onPageChange={setRequestedPage}
              onPageSizeChange={(size) => {
                setPageSize(size)
                setRequestedPage(1)
                setDisplayedPage(1)
              }}
              itemLabel={t('sandboxes')}
            />
          </>
        ) : (
          <EmptyState
            icon={SANDBOXES_PRODUCT_ICON}
            variant="card"
            title={t('Run code in a sandbox')}
            description={t(
              'A sandbox is a live workspace with a terminal and a file system. Create one to run commands, start processes and manage files, from the Console or the API.',
            )}
            action={
              <Button
                size="sm"
                className="h-9 text-[13px]"
                disabled={!canWrite}
                title={writeTooltip}
                onClick={() => setCreateOpen(true)}
              >
                {t('Create sandbox')}
              </Button>
            }
          />
        )}
      </div>

      <CreateSandbox
        projectId={projectId}
        orgId={project?.teamId}
        open={createOpen}
        onOpenChange={setCreateOpen}
        onCreate={handleCreate}
        isLoading={createMutation.isPending}
      />
      <ConfirmActionDialog
        open={deleteTarget !== null}
        onOpenChange={(open) => !open && setDeleteTarget(null)}
        title={t('Delete sandbox')}
        description={t(
          'The sandbox, its files and its processes are deleted. This cannot be undone.',
        )}
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={handleDelete}
        isConfirming={deleteMutation.isPending}
      />
      <ConfirmActionDialog
        open={stopTarget !== null}
        onOpenChange={(open) => !open && setStopTarget(null)}
        title={t('Stop sandbox')}
        description={t(
          'Its files are saved and its compute is freed. Running processes and open terminals end. Start it again to pick up where you left off.',
        )}
        confirmLabel={t('Stop')}
        onConfirm={() => stopTarget && void handleStatus(stopTarget, 'stopped')}
        isConfirming={statusMutation.isPending}
      />
    </div>
  )
}
