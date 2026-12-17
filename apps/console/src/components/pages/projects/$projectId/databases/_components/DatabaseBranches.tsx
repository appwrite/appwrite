import { useEffect, useMemo, useState, type ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import {
  AlertCircle,
  CirclePause,
  Clock,
  GitBranch,
  Plus,
  Trash2,
} from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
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
import { useDatabaseBranchParent } from '@/hooks/use-database-branch-parent'
import { useT } from '@/lib/i18n/translate'
import { SPREADSHEET_SCROLL_LAYER_CLASS } from '@/lib/layout/spreadsheet-sticky'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { openDialogAfterOverlayCloses } from '@/lib/utils/overlay-lock'
import {
  DATABASE_BRANCH_STATUS_LABELS,
  DatabaseBranchStatus,
  DatabaseBranchesView,
  databaseBranchExpiresAt,
  databaseBranchPricing,
  databaseBranchStatus,
  databaseBranchesView,
  describeDatabaseBranchPricing,
  describeExpiredDatabaseBranches,
  estimateDatabaseBranchCost,
  formatDatabaseBranchHourlyPrice,
  formatDatabaseBranchMonthlyPrice,
  isDatabaseBranchConnectable,
  pendingDatabaseBranch,
  pendingDatabaseBranchesDeadline,
  settlePendingDatabaseBranches,
  unlistedDatabaseBranches,
  type DatabaseBranchPricing,
  type PendingDatabaseBranch,
} from '@/lib/databases/database-branches'
import { DatabaseBranchParentState } from '@/lib/databases/database-branch-parent'
import type { NativeDedicatedEngine } from '@/lib/databases/native-dedicated-engine'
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
  engine: NativeDedicatedEngine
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

const STATUS_BADGE_VARIANTS = {
  [DatabaseBranchStatus.Creating]: 'warning',
  [DatabaseBranchStatus.Running]: 'success',
  [DatabaseBranchStatus.Sleeping]: 'info',
} as const satisfies Record<DatabaseBranchStatus, string>

function BranchStatusBadge({ status }: { status: DatabaseBranchStatus }) {
  const t = useT()
  return (
    <Badge
      variant={STATUS_BADGE_VARIANTS[status]}
      className="text-[10px]"
      title={
        isDatabaseBranchConnectable(status)
          ? undefined
          : t('Not connectable until the branch is created')
      }
    >
      {t(DATABASE_BRANCH_STATUS_LABELS[status])}
    </Badge>
  )
}

function BranchComputeCost({
  status,
  hourlyUsd,
}: {
  status: DatabaseBranchStatus
  hourlyUsd: number
}) {
  const t = useT()
  switch (status) {
    case DatabaseBranchStatus.Creating:
      return t('Not connectable yet')
    case DatabaseBranchStatus.Sleeping:
      return t('No compute while sleeping')
    default:
      return t('Compute {price}/hour').replace(
        '{price}',
        formatDatabaseBranchHourlyPrice(hourlyUsd),
      )
  }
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
        {t('Storage {price}/mo').replace(
          '{price}',
          formatDatabaseBranchMonthlyPrice(cost.storageMonthlyUsd),
        )}
      </span>
      <span>
        <BranchComputeCost status={status} hourlyUsd={cost.computeHourlyUsd} />
      </span>
    </div>
  )
}

function BranchRow({
  name,
  status,
  expiresAt,
  pricing,
  storageGb,
  showCost,
  actions,
}: {
  name: string
  status: DatabaseBranchStatus
  expiresAt: Date | null
  pricing: DatabaseBranchPricing
  storageGb: number
  showCost: boolean
  actions?: ReactNode
}) {
  const t = useT()
  return (
    <TableRow>
      <TableCell className={`${CELL_CLASS} ps-6 sm:ps-8`}>
        <span
          className="block truncate text-[13px] font-medium text-foreground"
          title={name}
        >
          {name}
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
          <BranchCost status={status} storageGb={storageGb} pricing={pricing} />
        </TableCell>
      ) : null}
      <TableCell className="px-4 py-3 text-end">{actions}</TableCell>
    </TableRow>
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
  const [expired, setExpired] = useState<PendingDatabaseBranch[]>([])
  const {
    branches,
    data,
    dataUpdatedAt,
    error,
    isError,
    isFetching,
    isLoading,
    refetch,
  } = useDatabaseBranches(projectId, databaseId, engine, pending.length > 0)
  const createBranch = useCreateDatabaseBranch(projectId, databaseId, engine)
  const deleteBranch = useDeleteDatabaseBranch(projectId, databaseId, engine)
  const [branchToDelete, setBranchToDelete] =
    useState<Models.DedicatedDatabaseBranch | null>(null)
  const parent = useDatabaseBranchParent(projectId, engine, database)

  useEffect(() => {
    const deadline = pendingDatabaseBranchesDeadline(pending)
    if (deadline === null) return
    const settle = () => {
      const settled = settlePendingDatabaseBranches(
        pending,
        data?.branches ?? [],
        Date.now(),
      )
      if (settled.waiting.length !== pending.length) {
        setPending(settled.waiting)
      }
      if (settled.expired.length > 0) {
        setExpired((current) => [
          ...current.filter(
            (branch) =>
              !settled.expired.some((overdue) => overdue.name === branch.name),
          ),
          ...settled.expired,
        ])
      }
    }
    settle()
    const timer = window.setTimeout(settle, Math.max(0, deadline - Date.now()))
    return () => window.clearTimeout(timer)
  }, [data, dataUpdatedAt, pending])

  const creating = useMemo(
    () => unlistedDatabaseBranches(pending, branches),
    [branches, pending],
  )
  const overdue = useMemo(
    () => unlistedDatabaseBranches(expired, branches),
    [branches, expired],
  )
  const view = databaseBranchesView({
    isLoading,
    isError,
    rows: branches.length + creating.length,
  })
  const errorMessage = isError
    ? getErrorMessage(error, t('Branches could not be loaded.'))
    : null
  const retryButton = (
    <Button
      type="button"
      variant="outline"
      size="sm"
      onClick={() => void refetch()}
      disabled={isFetching}
    >
      {t('Try again')}
    </Button>
  )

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
        pendingDatabaseBranch(input.name, input.ttl, Date.now()),
      ])
      setExpired((current) =>
        current.filter((branch) => branch.name !== input.name),
      )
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

  const overdueNotice =
    overdue.length > 0 ? (
      <div className="shrink-0 px-4 pt-4 sm:px-6">
        <Alert>
          <Clock className="h-4 w-4" />
          <AlertTitle>
            {t('Branch creation is taking longer than expected')}
          </AlertTitle>
          <AlertDescription className="flex flex-col items-start gap-3 sm:flex-row sm:items-center sm:justify-between">
            <p className="text-[13px]">
              {describeExpiredDatabaseBranches(overdue, t)}
            </p>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setExpired([])}
            >
              {t('Dismiss')}
            </Button>
          </AlertDescription>
        </Alert>
      </div>
    ) : null

  const parentNotice = parent.notice ? (
    <div className="shrink-0 px-4 pt-4 sm:px-6">
      <Alert>
        {parent.state === DatabaseBranchParentState.Paused ? (
          <CirclePause className="h-4 w-4" />
        ) : (
          <AlertCircle className="h-4 w-4" />
        )}
        <AlertTitle>{parent.notice.title}</AlertTitle>
        <AlertDescription>
          <p className="text-[13px]">{parent.notice.description}</p>
        </AlertDescription>
      </Alert>
    </div>
  ) : null

  const createDialog = (
    <CreateDatabaseBranchDialog
      open={createOpen}
      onOpenChange={onCreateOpenChange}
      onCreate={(input) => void handleCreate(input)}
      isCreating={createBranch.isPending}
      notice={parent.createNotice}
    />
  )

  if (view === DatabaseBranchesView.Error) {
    return (
      <>
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {parentNotice}
          {overdueNotice}
          <div className="flex min-h-0 flex-1 w-full items-center justify-center px-4 py-8">
            <div className="w-full max-w-sm">
              <EmptyState
                variant="centered"
                icon={AlertCircle}
                iconSize="md"
                title={t('Could not load branches')}
                description={errorMessage ?? undefined}
                className="w-full"
                action={retryButton}
              />
            </div>
          </div>
        </div>
        {createDialog}
      </>
    )
  }

  if (view === DatabaseBranchesView.Empty) {
    return (
      <>
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {parentNotice}
          {overdueNotice}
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
                    <span title={parent.createDisabledReason}>
                      <Button
                        size="sm"
                        onClick={() => onCreateOpenChange(true)}
                        disabled={parent.createDisabledReason !== undefined}
                      >
                        <Plus className="me-1.5 h-3.5 w-3.5" />
                        {t('Create branch')}
                      </Button>
                    </span>
                  ) : undefined
                }
              />
            </div>
          </div>
        </div>
        {createDialog}
      </>
    )
  }

  return (
    <>
      <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        {parentNotice}
        {overdueNotice}
        {errorMessage ? (
          <div className="shrink-0 px-4 pt-4 sm:px-6">
            <Alert variant="destructive">
              <AlertCircle className="h-4 w-4" />
              <AlertTitle>{t('Could not refresh branches')}</AlertTitle>
              <AlertDescription className="flex flex-col items-start gap-3 sm:flex-row sm:items-center sm:justify-between">
                <p className="text-[13px]">{errorMessage}</p>
                {retryButton}
              </AlertDescription>
            </Alert>
          </div>
        ) : null}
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
                {branches.map((branch) => (
                  <BranchRow
                    key={branch.branchId}
                    name={branch.branchName}
                    status={databaseBranchStatus(branch.status)}
                    expiresAt={databaseBranchExpiresAt(branch.expiresAt)}
                    pricing={pricing}
                    storageGb={storageGb}
                    showCost={showCost}
                    actions={
                      canWrite ? (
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
                      ) : null
                    }
                  />
                ))}
                {creating.map((branch) => (
                  <BranchRow
                    key={`pending-${branch.name}`}
                    name={branch.name}
                    status={DatabaseBranchStatus.Creating}
                    expiresAt={databaseBranchExpiresAt(branch.expiresAt)}
                    pricing={pricing}
                    storageGb={storageGb}
                    showCost={showCost}
                  />
                ))}
              </TableBody>
            </Table>
          </div>
        </div>
        {showCost ? (
          <div className="shrink-0 border-t border-border bg-background px-4 py-3 sm:px-6">
            <p className="text-[13px] text-muted-foreground">
              {describeDatabaseBranchPricing(pricing, t)}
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
        description={t(
          'Delete "{name}"? This action cannot be undone.',
        ).replace('{name}', branchToDelete?.branchName ?? '')}
        confirmLabel="Delete"
        confirmVariant="destructive"
        onConfirm={() => void handleDelete()}
        isConfirming={deleteBranch.isPending}
      />
    </>
  )
}
