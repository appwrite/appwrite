import { useEffect, useMemo, useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { GitBranch, Plus, Trash2 } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Skeleton } from '@/components/ui/skeleton'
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
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { SPREADSHEET_SCROLL_LAYER_CLASS } from '@/lib/layout/spreadsheet-sticky'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import {
  DATABASE_BRANCH_STATUS_LABELS,
  DatabaseBranchStatus,
  databaseBranchExpiresAt,
  databaseBranchPricing,
  databaseBranchStatus,
  estimateDatabaseBranchCost,
  formatDatabaseBranchHourlyPrice,
  formatDatabaseBranchMonthlyPrice,
  unlistedDatabaseBranches,
  type DatabaseBranchEngine,
  type DatabaseBranchPricing,
  type PendingDatabaseBranch,
} from '@/lib/databases/database-branches'
import {
  MYSQL_DATABASE_SPECS_SOURCE,
  POSTGRES_DATABASE_SPECS_SOURCE,
  useDatabaseSpecifications,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import {
  useCreateDatabaseBranch,
  useDatabaseBranches,
  useDeleteDatabaseBranch,
  type CreateDatabaseBranchInput,
} from '@/lib/react-query/hooks/dedicated-database-branches'
import { CreateDatabaseBranchDialog } from './CreateDatabaseBranchDialog'
import { useDatabaseAdminOperationsAccess } from './DatabaseOperationsLockContext'

type DatabaseBranchesProps = {
  projectId: string
  databaseId: string
  engine: DatabaseBranchEngine
  database: Models.DedicatedDatabase | null | undefined
  createOpen: boolean
  onCreateOpenChange: (open: boolean) => void
}

const SKELETON_ROW_COUNT = 4

const TABLE_CLASS = 'w-full min-w-[48rem] table-fixed'

const TABLE_SCROLL_CLASS = `${SPREADSHEET_SCROLL_LAYER_CLASS} min-w-[48rem]`

const TABLE_HEAD_CLASS =
  'sticky top-0 z-10 bg-background px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground shadow-[inset_0_-1px_0_var(--border)]'

const CELL_CLASS = 'min-w-0 whitespace-nowrap px-4 py-3'

function BranchesTableHead({ showCost }: { showCost: boolean }) {
  const t = useT()
  return (
    <TableHeader>
      <TableRow className="border-b border-border hover:bg-transparent">
        <TableHead className={`${TABLE_HEAD_CLASS} ps-6 sm:ps-8`}>
          {t('Name')}
        </TableHead>
        <TableHead className={TABLE_HEAD_CLASS}>{t('Status')}</TableHead>
        <TableHead className={TABLE_HEAD_CLASS}>{t('Expires')}</TableHead>
        {showCost ? (
          <TableHead className={TABLE_HEAD_CLASS}>
            {t('Estimated cost')}
          </TableHead>
        ) : null}
        <TableHead className={TABLE_HEAD_CLASS} aria-label={t('Actions')} />
      </TableRow>
    </TableHeader>
  )
}

function BranchesColumns({ showCost }: { showCost: boolean }) {
  return (
    <colgroup>
      <col className="w-[16rem]" />
      <col className="w-[8rem]" />
      <col className="w-[10rem]" />
      {showCost ? <col /> : null}
      <col className="w-[80px]" />
    </colgroup>
  )
}

function BranchStatusBadge({ status }: { status: DatabaseBranchStatus }) {
  const t = useT()
  return (
    <Badge
      variant={status === DatabaseBranchStatus.Running ? 'success' : 'info'}
      className="text-[10px]"
    >
      {t(DATABASE_BRANCH_STATUS_LABELS[status])}
    </Badge>
  )
}

function BranchCost({
  status,
  storageGb,
  pricing,
}: {
  status: DatabaseBranchStatus
  storageGb: number
  pricing: DatabaseBranchPricing
}) {
  const t = useT()
  const cost = estimateDatabaseBranchCost(status, storageGb, pricing)
  return (
    <div className="flex min-w-0 flex-col text-[13px] text-muted-foreground">
      <span>
        {t('Storage')}{' '}
        {formatDatabaseBranchMonthlyPrice(cost.storageMonthlyUsd)}
      </span>
      <span>
        {cost.accruesCompute
          ? `${t('Compute')} ${formatDatabaseBranchHourlyPrice(cost.computeHourlyUsd)}`
          : t('No compute while sleeping')}
      </span>
    </div>
  )
}

export function DatabaseBranches({
  projectId,
  databaseId,
  engine,
  database,
  createOpen,
  onCreateOpenChange,
}: DatabaseBranchesProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { canWrite } = useDatabaseAdminOperationsAccess()
  const { project } = useProject(projectId)
  const { plan } = useOrganizationPlan(project?.teamId)
  const { data: specifications } = useDatabaseSpecifications(
    projectId,
    engine === 'mysql'
      ? MYSQL_DATABASE_SPECS_SOURCE
      : POSTGRES_DATABASE_SPECS_SOURCE,
  )

  const [pending, setPending] = useState<PendingDatabaseBranch[]>([])
  const { branches, data, dataUpdatedAt, isLoading } = useDatabaseBranches(
    projectId,
    databaseId,
    engine,
    pending.length > 0,
  )
  const createBranch = useCreateDatabaseBranch(projectId, databaseId, engine)
  const deleteBranch = useDeleteDatabaseBranch(projectId, databaseId, engine)
  const [branchToDelete, setBranchToDelete] =
    useState<Models.DedicatedDatabaseBranch | null>(null)

  useEffect(() => {
    if (!data) return
    setPending((current) => {
      if (current.length === 0) return current
      const unlisted = unlistedDatabaseBranches(
        current,
        data.branches,
        Date.now(),
      )
      return unlisted.length === current.length ? current : unlisted
    })
  }, [data, dataUpdatedAt])

  const creating = useMemo(() => {
    const listed = new Set(branches.map((branch) => branch.branchName))
    return pending.filter((branch) => !listed.has(branch.name))
  }, [branches, pending])

  const showCost = features.billing
  const pricing = useMemo(
    () =>
      databaseBranchPricing(
        plan,
        specifications?.specifications.find(
          (specification) => specification.slug === database?.specification,
        ),
      ),
    [database?.specification, plan, specifications?.specifications],
  )
  const storageGb = database?.storage ?? 0

  const handleCreate = async (input: CreateDatabaseBranchInput) => {
    try {
      await createBranch.mutateAsync(input)
      setPending((current) => [
        ...current.filter((branch) => branch.name !== input.name),
        { name: input.name, createdAt: Date.now() },
      ])
      toast.success(t('Branch creation started'))
      onCreateOpenChange(false)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to create branch')))
    }
  }

  const handleDelete = async () => {
    if (!branchToDelete) return
    const branch = branchToDelete
    try {
      await deleteBranch.mutateAsync(branch.branchId)
      toast.success(t('Branch deletion started'))
      setBranchToDelete(null)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to delete branch')))
    }
  }

  const createDialog = (
    <CreateDatabaseBranchDialog
      open={createOpen}
      onOpenChange={onCreateOpenChange}
      onCreate={(input) => void handleCreate(input)}
      isCreating={createBranch.isPending}
    />
  )

  if (!isLoading && branches.length === 0 && creating.length === 0) {
    return (
      <>
        <div className="flex min-h-0 flex-1 w-full items-center justify-center px-4 py-8">
          <div className="w-full max-w-sm">
            <EmptyState
              variant="centered"
              icon={GitBranch}
              iconSize="md"
              title={t('No branches yet')}
              description={t(
                'Create a branch to test schema changes or run experiments on a full copy of this database.',
              )}
              isEmpty
              className="w-full"
              action={
                canWrite ? (
                  <Button size="sm" onClick={() => onCreateOpenChange(true)}>
                    <Plus className="me-1.5 h-3.5 w-3.5" />
                    {t('Create branch')}
                  </Button>
                ) : undefined
              }
            />
          </div>
        </div>
        {createDialog}
      </>
    )
  }

  return (
    <>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <div
          className="relative min-h-0 min-w-0 flex-1 overflow-auto"
          aria-busy={isLoading}
        >
          <div className={TABLE_SCROLL_CLASS}>
            <Table withScrollContainer={false} className={TABLE_CLASS}>
              <BranchesColumns showCost={showCost} />
              <BranchesTableHead showCost={showCost} />
              <TableBody>
                {isLoading
                  ? Array.from({ length: SKELETON_ROW_COUNT }, (_, index) => (
                      <TableRow key={index} className="hover:bg-transparent">
                        <TableCell className={`${CELL_CLASS} ps-6 sm:ps-8`}>
                          <Skeleton className="h-3.5 w-32" />
                        </TableCell>
                        <TableCell className={CELL_CLASS}>
                          <Skeleton className="h-5 w-16 rounded" />
                        </TableCell>
                        <TableCell className={CELL_CLASS}>
                          <Skeleton className="h-3.5 w-20" />
                        </TableCell>
                        {showCost ? (
                          <TableCell className={CELL_CLASS}>
                            <Skeleton className="h-3.5 w-28" />
                          </TableCell>
                        ) : null}
                        <TableCell className={CELL_CLASS} />
                      </TableRow>
                    ))
                  : null}
                {branches.map((branch) => {
                  const status = databaseBranchStatus(branch.status)
                  const expiresAt = databaseBranchExpiresAt(branch.expiresAt)
                  return (
                    <TableRow key={branch.branchId}>
                      <TableCell className={`${CELL_CLASS} ps-6 sm:ps-8`}>
                        <span
                          className="block truncate text-[13px] font-medium text-foreground"
                          title={branch.branchName}
                        >
                          {branch.branchName}
                        </span>
                      </TableCell>
                      <TableCell className={CELL_CLASS}>
                        <BranchStatusBadge status={status} />
                      </TableCell>
                      <TableCell className={CELL_CLASS}>
                        {expiresAt ? (
                          <DateTooltip
                            date={expiresAt}
                            className="text-[13px] text-muted-foreground"
                          />
                        ) : (
                          <span className="text-[13px] text-muted-foreground">
                            {t('Never')}
                          </span>
                        )}
                      </TableCell>
                      {showCost ? (
                        <TableCell className={CELL_CLASS}>
                          <BranchCost
                            status={status}
                            storageGb={storageGb}
                            pricing={pricing}
                          />
                        </TableCell>
                      ) : null}
                      <TableCell className="px-4 py-3 text-end">
                        {canWrite ? (
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <RowActionsMenuTrigger />
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end">
                              <DropdownMenuItem
                                onSelect={() =>
                                  openDialogAfterOverlayCloses(() =>
                                    setBranchToDelete(branch),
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
                  )
                })}
                {creating.map((branch) => (
                  <TableRow key={`pending-${branch.name}`}>
                    <TableCell className={`${CELL_CLASS} ps-6 sm:ps-8`}>
                      <span className="block truncate text-[13px] font-medium text-foreground">
                        {branch.name}
                      </span>
                    </TableCell>
                    <TableCell className={CELL_CLASS}>
                      <Badge variant="warning" className="text-[10px]">
                        {t('Creating')}
                      </Badge>
                    </TableCell>
                    <TableCell className={CELL_CLASS} />
                    {showCost ? <TableCell className={CELL_CLASS} /> : null}
                    <TableCell className={CELL_CLASS} />
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        </div>
        {showCost ? (
          <div className="shrink-0 border-t border-border bg-background px-4 py-3 sm:px-6">
            <p className="text-[13px] text-muted-foreground">
              {t('Branch compute')}{' '}
              {formatDatabaseBranchHourlyPrice(pricing.hourlyPrice)}.{' '}
              {t('Included hours per month')}: {pricing.includedHours}.{' '}
              {t('Storage is billed per GB-month at the overage rate.')}
            </p>
          </div>
        ) : null}
      </div>
      {createDialog}
      <ConfirmActionDialog
        open={branchToDelete !== null}
        onOpenChange={(open) => {
          if (!open) setBranchToDelete(null)
        }}
        title="Delete branch"
        description={`${t('Delete')} "${branchToDelete?.branchName ?? ''}"? ${t('This action cannot be undone.')}`}
        confirmLabel="Delete"
        confirmVariant="destructive"
        onConfirm={() => void handleDelete()}
        isConfirming={deleteBranch.isPending}
      />
    </>
  )
}
