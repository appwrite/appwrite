import { useCallback, useMemo, useState } from 'react'
import { AlertCircle, Cable } from 'lucide-react'
import { toast } from 'sonner'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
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
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { getIntlLocale } from '@/lib/i18n/date-format'
import {
  mapDedicatedDatabaseSpecifications,
  parseDatabaseMaxConnections,
} from '@/lib/database-specs'
import type { MongoCurrentOp } from '@/lib/mongo/commands'
import { formatShell } from '@/lib/mongo/ejson'
import {
  compareMongoConnections,
  formatMongoDriver,
  formatMongoDuration,
  isLongRunningMongoOp,
  matchesMongoConnectionFilter,
  matchesMongoConnectionSearch,
  mongoCommandPreview,
  mongoConnectionKey,
  mongoConnectionLabel,
  mongoOperationCollection,
  mongoOperationName,
  mongoRunningSeconds,
  type MongoConnectionFilter,
} from '@/lib/mongo/metrics'
import {
  MONGO_DATABASE_SPECS_SOURCE,
  useDatabaseSpecifications,
  useKillMongoOp,
  useMongoConnections,
  useMongoDatabase,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { useDatabaseAdminOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { useMongoDatabaseHeaderSlot } from './_components/MongoDatabaseHeaderSlotContext'
import { MongoConnectionDrawer } from './_components/MongoConnectionDrawer'
import {
  MongoConnectionContextMenu,
  MongoConnectionRowActionsMenu,
} from './_components/MongoConnectionMenus'
import { MongoConnectionStateBadge } from './_components/MongoConnectionStateBadge'

type MongoConnectionDetailsProps = {
  projectId: string
  databaseId: string
}

const STATE_FILTERS: Array<{ id: MongoConnectionFilter; label: string }> = [
  { id: 'all', label: 'All' },
  { id: 'active', label: 'Active' },
  { id: 'idle', label: 'Idle' },
  { id: 'waiting', label: 'Waiting for lock' },
  { id: 'long-running', label: 'Long-running' },
]

/** Rows carry it, so a press on one never dismisses the drawer it opens. */
const ROW_SELECTOR = '[data-mongo-connection]'

const connectionsTableClassName = 'w-full min-w-[60rem] table-fixed'

const headClassName =
  'sticky top-0 z-10 bg-background px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground shadow-[inset_0_-1px_0_var(--border)]'

function ConnectionsTableColGroup() {
  return (
    <colgroup>
      <col className="w-[7.5rem]" />
      <col className="w-[11rem]" />
      <col className="w-[11rem]" />
      <col className="w-[9.5rem]" />
      <col className="w-[6rem]" />
      <col className="" />
      <col className="w-16" />
    </colgroup>
  )
}

function ConnectionsTableHead() {
  const t = useT()
  return (
    <TableHeader>
      <TableRow className="border-b border-border hover:bg-transparent">
        <TableHead className={cn(headClassName, 'ps-6 sm:ps-8')}>
          {t('Connection')}
        </TableHead>
        <TableHead className={headClassName}>{t('Client')}</TableHead>
        <TableHead className={headClassName}>{t('Application')}</TableHead>
        <TableHead className={headClassName}>{t('Connection state')}</TableHead>
        <TableHead className={headClassName}>{t('Duration')}</TableHead>
        <TableHead className={headClassName}>{t('Operation')}</TableHead>
        <TableHead className={cn(headClassName, 'text-end')} />
      </TableRow>
    </TableHeader>
  )
}

/** Client connections in use against the compute tier's limit. */
function ConnectionsLimit({
  projectId,
  databaseId,
  clientCount,
  isLoading,
}: {
  projectId: string
  databaseId: string
  clientCount: number
  isLoading: boolean
}) {
  const t = useT()
  const { database } = useMongoDatabase(projectId, databaseId)
  const { data: specificationsData } = useDatabaseSpecifications(
    projectId,
    MONGO_DATABASE_SPECS_SOURCE,
  )
  const maxConnections = useMemo(() => {
    const spec = mapDedicatedDatabaseSpecifications(
      specificationsData?.specifications,
    ).find((option) => option.id === database?.specification)
    return parseDatabaseMaxConnections(spec?.connections)
  }, [database?.specification, specificationsData?.specifications])

  if (maxConnections == null) return null
  const percent = (clientCount / maxConnections) * 100

  return (
    <TooltipProvider delayDuration={0}>
      <Tooltip>
        <TooltipTrigger asChild>
          <span
            className={cn(
              'shrink-0 text-[13px] tabular-nums',
              percent >= 90
                ? 'text-red-500'
                : percent >= 75
                  ? 'text-amber-600 dark:text-amber-500'
                  : 'text-muted-foreground',
            )}
          >
            {isLoading ? '-' : clientCount.toLocaleString(getIntlLocale())} /{' '}
            {maxConnections.toLocaleString(getIntlLocale())}
          </span>
        </TooltipTrigger>
        <TooltipContent side="bottom" className="max-w-xs text-[12px]">
          <p>
            {t(
              'Client connections in use, against the limit of this compute tier. Connections the Console opens are not counted.',
            )}
          </p>
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  )
}

/**
 * Shown in place of the list where the API refuses `$currentOp`, which lists
 * connections, and `killOp`, which ends them.
 */
export function MongoConnectionsUnavailable() {
  const t = useT()
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-10 sm:px-6">
      <EmptyState
        icon={Cable}
        title={t('Connections are not available in the Console')}
        description={t(
          'Listing and ending connections needs $currentOp and killOp, which the Console cannot run on this database. Connect with mongosh and run db.currentOp() to see them. The Monitor tab charts how many connections are open.',
        )}
        isEmpty
      />
    </div>
  )
}

export function MongoConnectionDetails({
  projectId,
  databaseId,
}: MongoConnectionDetailsProps) {
  const t = useT()
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to manage connections.",
    ),
  })

  const [search, setSearch] = useState('')
  const [stateFilter, setStateFilter] = useState<MongoConnectionFilter>('all')
  const [showInternal, setShowInternal] = useState(false)
  const [selected, setSelected] = useState<MongoCurrentOp | null>(null)
  // A drawer reopened while it animates out would stack a second overlay.
  const [drawerSession, setDrawerSession] = useState(0)
  const [pendingKill, setPendingKill] = useState<MongoCurrentOp | null>(null)

  const { operations, isLoading, isFetching, error, refetch } =
    useMongoConnections(projectId, databaseId)
  const killOp = useKillMongoOp(projectId, databaseId)

  const refresh = useCallback(() => void refetch(), [refetch])
  useMongoDatabaseHeaderSlot({
    searchPlaceholder: t('Search connections...'),
    searchValue: search,
    onSearchChange: setSearch,
    showRefresh: true,
    onRefresh: refresh,
    isRefreshing: isFetching,
  })

  const clientCount = useMemo(
    () => operations.filter((operation) => !operation.internal).length,
    [operations],
  )

  const scopedConnections = useMemo(
    () =>
      operations.filter(
        (operation) =>
          (showInternal || !operation.internal) &&
          matchesMongoConnectionSearch(operation, search),
      ),
    [operations, search, showInternal],
  )

  const filteredConnections = useMemo(
    () =>
      scopedConnections
        .filter((operation) =>
          matchesMongoConnectionFilter(operation, stateFilter),
        )
        .sort(compareMongoConnections),
    [scopedConnections, stateFilter],
  )

  const filterCounts = useMemo(() => {
    const counts = Object.fromEntries(
      STATE_FILTERS.map((filter) => [filter.id, 0]),
    ) as Record<MongoConnectionFilter, number>
    for (const operation of scopedConnections) {
      for (const filter of STATE_FILTERS) {
        if (matchesMongoConnectionFilter(operation, filter.id)) {
          counts[filter.id] += 1
        }
      }
    }
    return counts
  }, [scopedConnections])

  const selectedKey = selected ? mongoConnectionKey(selected) : null
  const liveSelected = useMemo(
    () =>
      selectedKey
        ? (operations.find(
            (operation) => mongoConnectionKey(operation) === selectedKey,
          ) ?? null)
        : null,
    [operations, selectedKey],
  )

  const openDrawer = useCallback(
    (operation: MongoCurrentOp) => {
      if (selected === null) setDrawerSession((session) => session + 1)
      setSelected(operation)
    },
    [selected],
  )

  const killDisabledReason = useCallback(
    (operation: MongoCurrentOp): string | undefined => {
      if (!canWrite) return writeTooltip
      if (!operation.active || operation.opid == null) {
        return t(
          'This connection is idle, so there is no operation to kill. MongoDB has no command to close a client connection: the app or its driver closes it.',
        )
      }
      return undefined
    },
    [canWrite, t, writeTooltip],
  )

  const confirmKill = useCallback(async () => {
    const target = pendingKill
    if (!target?.opid) return
    try {
      await killOp.mutateAsync(target.opid)
      toast.success(t('Operation killed'))
    } catch (killError) {
      // Without the killop privilege, MongoDB answers a kill for an op that
      // has already ended as unauthorized, so look for it before failing.
      const { data } = await refetch()
      const running = data?.some(
        (operation) => operation.active && operation.id === target.id,
      )
      if (data && !running) {
        toast.info(t('The operation finished before it could be killed.'))
      } else {
        toast.error(getErrorMessage(killError) ?? t('Failed to kill operation'))
      }
    } finally {
      setPendingKill(null)
    }
  }, [killOp, pendingKill, refetch, t])

  const errorMessage = error ? getErrorMessage(error) : null
  const hasFilters = search.trim() !== '' || stateFilter !== 'all'
  const onlyInternal =
    !showInternal && clientCount === 0 && operations.length > 0

  const [killConnectionBefore, killConnectionAfter = ''] = t(
    'This operation runs on connection {connection}.',
  ).split('{connection}')

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      {errorMessage ? (
        <div className="shrink-0 px-4 pb-4 pt-4 sm:px-6">
          <Alert variant="destructive">
            <AlertCircle className="h-4 w-4" />
            <AlertTitle>{t('Failed to load connections')}</AlertTitle>
            <AlertDescription className="text-[13px]">
              {errorMessage}
            </AlertDescription>
          </Alert>
        </div>
      ) : null}

      <div className="shrink-0 border-b border-border bg-background px-4 py-3 sm:px-6">
        <div className="flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
          <div className="flex flex-wrap items-center gap-2">
            {STATE_FILTERS.map((filter) => {
              const active = stateFilter === filter.id
              return (
                <Button
                  key={filter.id}
                  type="button"
                  variant={active ? 'secondary' : 'outline'}
                  size="sm"
                  className="h-8 text-[12px]"
                  onClick={() => setStateFilter(filter.id)}
                >
                  {t(filter.label)}
                  <span className="ms-1.5 text-muted-foreground">
                    {filterCounts[filter.id]}
                  </span>
                </Button>
              )
            })}
          </div>
          <div className="flex flex-wrap items-center gap-4">
            <TooltipProvider delayDuration={0}>
              <Tooltip>
                <TooltipTrigger asChild>
                  <div className="flex items-center gap-2">
                    <Switch
                      id="mongo-connections-internal"
                      checked={showInternal}
                      onCheckedChange={setShowInternal}
                    />
                    <Label
                      htmlFor="mongo-connections-internal"
                      className="cursor-pointer text-[13px] font-normal text-muted-foreground"
                    >
                      {t('Show Console connections')}
                    </Label>
                  </div>
                </TooltipTrigger>
                <TooltipContent side="bottom" className="max-w-xs text-[12px]">
                  <p>
                    {t(
                      'Connections the Console opens to run your commands and to read this list.',
                    )}
                  </p>
                </TooltipContent>
              </Tooltip>
            </TooltipProvider>
            <ConnectionsLimit
              projectId={projectId}
              databaseId={databaseId}
              clientCount={clientCount}
              isLoading={isLoading}
            />
          </div>
        </div>
      </div>

      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        {isLoading && operations.length === 0 ? (
          <div
            className="flex min-h-0 flex-1 items-center justify-center"
            role="status"
            aria-live="polite"
          >
            <p className="text-[13px] text-muted-foreground">
              {t('Loading connections...')}
            </p>
          </div>
        ) : filteredConnections.length > 0 ? (
          <>
            <div className="relative min-h-0 min-w-0 flex-1 overflow-auto">
              <Table
                withScrollContainer={false}
                className={connectionsTableClassName}
              >
                <ConnectionsTableColGroup />
                <ConnectionsTableHead />
                <TableBody>
                  {filteredConnections.map((operation) => {
                    const key = mongoConnectionKey(operation)
                    const isSelected = selectedKey === key
                    const command = mongoCommandPreview(operation)
                    const driver = formatMongoDriver(operation)
                    // The Console's own connections name the service they come from.
                    const clientDetail = operation.internal
                      ? [operation.appName, driver].filter(Boolean).join(' · ')
                      : driver
                    const killReason = killDisabledReason(operation)
                    const label = mongoConnectionLabel(operation)
                    const longRunning = isLongRunningMongoOp(operation)
                    const commandText = command ? formatShell(command, 0) : null
                    const collection = mongoOperationCollection(operation)
                    const openDetails = () => openDrawer(operation)
                    const requestKill = () => setPendingKill(operation)

                    return (
                      <MongoConnectionContextMenu
                        key={key}
                        operation={operation}
                        killDisabledReason={killReason}
                        onOpenDetails={openDetails}
                        onKill={requestKill}
                      >
                        <TableRow
                          data-mongo-connection={key}
                          role="button"
                          tabIndex={0}
                          data-state={isSelected ? 'selected' : undefined}
                          aria-label={t(
                            'Open connection details for {connection}',
                          ).replace('{connection}', label)}
                          className={cn(
                            'cursor-pointer',
                            longRunning &&
                              'bg-amber-500/5 hover:bg-amber-500/10',
                            isSelected && 'bg-muted/60 hover:bg-muted/60',
                          )}
                          onClick={openDetails}
                          onKeyDown={(event) => {
                            if (event.key === 'Enter' || event.key === ' ') {
                              event.preventDefault()
                              openDetails()
                            }
                          }}
                        >
                          <TableCell className="overflow-hidden whitespace-nowrap px-4 py-3 ps-6 sm:ps-8">
                            <span className="block truncate font-mono text-[13px] text-foreground">
                              {label}
                            </span>
                          </TableCell>
                          <TableCell className="min-w-0 whitespace-nowrap px-4 py-3">
                            <span
                              className="block truncate font-mono text-[13px] text-muted-foreground"
                              title={operation.client ?? undefined}
                            >
                              {operation.client ?? '-'}
                            </span>
                          </TableCell>
                          <TableCell className="min-w-0 whitespace-nowrap px-4 py-3">
                            <span
                              className={cn(
                                'block truncate text-[13px]',
                                operation.appName
                                  ? 'font-medium text-foreground'
                                  : 'text-muted-foreground',
                              )}
                              title={operation.appName ?? undefined}
                            >
                              {operation.internal
                                ? t('Console')
                                : (operation.appName ?? t('No app name'))}
                            </span>
                            {clientDetail ? (
                              <span
                                className="mt-0.5 block truncate text-[12px] text-muted-foreground"
                                title={clientDetail}
                              >
                                {clientDetail}
                              </span>
                            ) : null}
                          </TableCell>
                          <TableCell className="min-w-0 whitespace-nowrap px-4 py-3">
                            <div className="flex flex-wrap items-center gap-1.5">
                              <MongoConnectionStateBadge
                                operation={operation}
                              />
                              {longRunning ? (
                                <Badge
                                  variant="warning"
                                  className="shrink-0 text-[10px]"
                                >
                                  {t('Long-running')}
                                </Badge>
                              ) : null}
                            </div>
                          </TableCell>
                          <TableCell className="min-w-0 whitespace-nowrap px-4 py-3">
                            <span className="text-[13px] text-muted-foreground">
                              {formatMongoDuration(
                                mongoRunningSeconds(operation),
                              )}
                            </span>
                          </TableCell>
                          <TableCell className="min-w-0 whitespace-nowrap px-4 py-3">
                            {operation.active ? (
                              <>
                                <span
                                  dir="ltr"
                                  className="block truncate font-mono text-[13px] text-foreground"
                                  title={operation.ns || undefined}
                                >
                                  {collection ??
                                    mongoOperationName(operation) ??
                                    '-'}
                                </span>
                                {commandText ? (
                                  <span
                                    dir="ltr"
                                    className="mt-0.5 block truncate font-mono text-[12px] text-muted-foreground"
                                    title={commandText}
                                  >
                                    {commandText}
                                  </span>
                                ) : null}
                              </>
                            ) : (
                              <span className="text-[13px] text-muted-foreground">
                                -
                              </span>
                            )}
                          </TableCell>
                          <TableCell
                            className="px-4 py-3 text-end"
                            onClick={(event) => event.stopPropagation()}
                          >
                            <div className="flex justify-end">
                              <MongoConnectionRowActionsMenu
                                operation={operation}
                                killDisabledReason={killReason}
                                onOpenDetails={openDetails}
                                onKill={requestKill}
                              />
                            </div>
                          </TableCell>
                        </TableRow>
                      </MongoConnectionContextMenu>
                    )
                  })}
                </TableBody>
              </Table>
            </div>
            <div className="h-[54px] shrink-0 border-t border-border bg-background px-4 sm:px-6">
              <div className="flex h-full items-center justify-between gap-3 py-3">
                <p className="text-[13px] text-muted-foreground">
                  {filteredConnections.length === scopedConnections.length
                    ? (scopedConnections.length === 1
                        ? t('{count} connection')
                        : t('{count} connections')
                      ).replace('{count}', String(scopedConnections.length))
                    : t('{count} of {total} connections')
                        .replace('{count}', String(filteredConnections.length))
                        .replace('{total}', String(scopedConnections.length))}
                </p>
                <p className="text-[12px] text-muted-foreground">
                  {t('Refreshes every 30 seconds')}
                </p>
              </div>
            </div>
          </>
        ) : (
          <EmptyState
            icon={Cable}
            title={
              hasFilters
                ? undefined
                : onlyInternal
                  ? t('No client connections')
                  : t('No connections')
            }
            description={
              hasFilters
                ? undefined
                : onlyInternal
                  ? t(
                      'Only the Console is connected to this database. Turn on Show Console connections to see its connections.',
                    )
                  : t(
                      'Client connections appear here when apps connect to this database.',
                    )
            }
            isEmpty={scopedConnections.length === 0}
            hasFilters={hasFilters}
            variant="centered"
          />
        )}
      </div>

      <MongoConnectionDrawer
        key={drawerSession}
        open={selected != null}
        onOpenChange={(open) => {
          if (!open) setSelected(null)
        }}
        operation={liveSelected ?? selected}
        closed={selected != null && liveSelected == null}
        killDisabledReason={
          liveSelected ? killDisabledReason(liveSelected) : undefined
        }
        onKill={setPendingKill}
        isKillPending={killOp.isPending}
        onPointerDownOutside={(event) => {
          const target = event.target
          if (target instanceof Element && target.closest(ROW_SELECTOR)) {
            event.preventDefault()
          }
        }}
      />

      <ConfirmActionDialog
        open={pendingKill != null}
        onOpenChange={(open) => {
          if (!open) setPendingKill(null)
        }}
        title={
          pendingKill
            ? t('Kill operation {operation}?').replace(
                '{operation}',
                pendingKill.id,
              )
            : t('Kill operation?')
        }
        description={
          pendingKill ? (
            <>
              {killConnectionBefore}
              <span className="font-mono">
                {mongoConnectionLabel(pendingKill)}
              </span>
              {killConnectionAfter}{' '}
              {t(
                'MongoDB stops it at its next interrupt point and returns an error to the client. The connection stays open.',
              )}
            </>
          ) : null
        }
        confirmLabel={t('Kill operation')}
        confirmVariant="destructive"
        onConfirm={() => void confirmKill()}
        isConfirming={killOp.isPending}
        // Above the connection drawer, which it opens from.
        contentClassName="z-[130]"
        overlayClassName="z-[130]"
      />
    </div>
  )
}
