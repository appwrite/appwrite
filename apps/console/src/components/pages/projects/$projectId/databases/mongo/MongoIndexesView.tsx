import { useCallback, useMemo, useState, type ReactNode } from 'react'
import {
  ArrowDown,
  ArrowUp,
  Copy,
  Eye,
  EyeOff,
  Key,
  Timer,
  Trash2,
} from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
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
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { formatBinaryBytes } from '@/lib/utils/byte-display-unit'
import {
  useDropMongoIndex,
  useHideMongoIndex,
  useMongoCollection,
  useMongoCollectionStats,
  useMongoIndexes,
  useMongoSchema,
  useUpdateMongoIndexTtl,
} from '@/lib/react-query/hooks'
import type { MongoIndex, MongoIndexKind } from '@/lib/mongo/commands'
import { formatInline, formatShell } from '@/lib/mongo/ejson'
import { schemaPaths } from '@/lib/mongo/schema'
import { useDatabaseTableOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { useMongoCollectionHeaderSlot } from './_components/MongoCollectionHeaderSlotContext'
import { MongoIndexDrawer } from './_components/MongoIndexDrawer'

const KIND_LABELS: Record<MongoIndexKind, string> = {
  regular: 'Regular',
  compound: 'Compound',
  text: 'Text',
  geospatial: 'Geospatial',
  hashed: 'Hashed',
  wildcard: 'Wildcard',
  clustered: 'Clustered',
}

const DEFAULT_INDEX = '_id_'

/** `86400` → `1 day`, the way TTLs are usually read. */
function formatDuration(seconds: number, t: (text: string) => string): string {
  const units: [number, string, string][] = [
    [86_400, t('day'), t('days')],
    [3_600, t('hour'), t('hours')],
    [60, t('minute'), t('minutes')],
  ]
  for (const [size, one, many] of units) {
    if (seconds >= size && seconds % size === 0) {
      const count = seconds / size
      return `${count.toLocaleString(getIntlLocale())} ${count === 1 ? one : many}`
    }
  }
  return `${seconds.toLocaleString(getIntlLocale())} ${seconds === 1 ? t('second') : t('seconds')}`
}

function indexDefinition(index: MongoIndex): string {
  return formatShell(index.raw)
}

function matchesSearch(index: MongoIndex, search: string): boolean {
  const needle = search.trim().toLowerCase()
  if (!needle) return true
  return [index.name, index.kind, ...index.key.map((part) => part.field)].some(
    (value) => value.toLowerCase().includes(needle),
  )
}

type IndexActions = {
  canWrite: boolean
  writeTooltip?: string
  onHide: (index: MongoIndex) => void
  onTtl: (index: MongoIndex) => void
  onCopy: (index: MongoIndex) => void
  onDelete: (index: MongoIndex) => void
}

function IndexMenuItems({
  index,
  actions,
  Item,
  Separator,
}: {
  index: MongoIndex
  actions: IndexActions
  Item: typeof DropdownMenuItem | typeof ContextMenuItem
  Separator: typeof DropdownMenuSeparator | typeof ContextMenuSeparator
}) {
  const t = useT()
  const isDefault = index.name === DEFAULT_INDEX || index.kind === 'clustered'
  return (
    <>
      {!isDefault ? (
        <Item
          disabled={!actions.canWrite}
          onSelect={() => actions.onHide(index)}
        >
          <MenuItemContent icon={index.hidden ? Eye : EyeOff}>
            {index.hidden ? t('Unhide index') : t('Hide index')}
          </MenuItemContent>
        </Item>
      ) : null}
      {index.expireAfterSeconds !== null ? (
        <Item
          disabled={!actions.canWrite}
          onSelect={() => actions.onTtl(index)}
        >
          <MenuItemContent icon={Timer}>
            {t('Update time to live')}
          </MenuItemContent>
        </Item>
      ) : null}
      <Item onSelect={() => actions.onCopy(index)}>
        <MenuItemContent icon={Copy}>{t('Copy definition')}</MenuItemContent>
      </Item>
      {!isDefault ? (
        <>
          <Separator />
          <Item
            disabled={!actions.canWrite}
            onSelect={() => actions.onDelete(index)}
          >
            <MenuItemContent icon={Trash2}>{t('Delete')}</MenuItemContent>
          </Item>
        </>
      ) : null}
    </>
  )
}

function KeyChip({ field, value }: MongoIndex['key'][number]) {
  return (
    <code className="inline-flex items-center gap-1 rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-foreground">
      {field}
      {value === 1 ? (
        <ArrowUp className="h-3 w-3 text-muted-foreground" />
      ) : value === -1 ? (
        <ArrowDown className="h-3 w-3 text-muted-foreground" />
      ) : (
        <span className="text-muted-foreground">{String(value)}</span>
      )}
    </code>
  )
}

function Property({
  children,
  tooltip,
}: {
  children: ReactNode
  tooltip?: string
}) {
  const badge = (
    <Badge variant="outline" className="text-[11px] font-medium">
      {children}
    </Badge>
  )
  if (!tooltip) return badge
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">{badge}</span>
      </TooltipTrigger>
      <TooltipContent side="top" className="max-w-sm">
        <p className="font-mono text-[11px] break-all">{tooltip}</p>
      </TooltipContent>
    </Tooltip>
  )
}

export function MongoIndexesView({
  projectId,
  databaseId,
  collection,
}: {
  projectId: string
  databaseId: string
  collection: string
}) {
  const t = useT()
  const { collection: info } = useMongoCollection(
    projectId,
    databaseId,
    collection,
  )
  const indexes = useMongoIndexes(projectId, databaseId, collection)
  const stats = useMongoCollectionStats(
    projectId,
    databaseId,
    collection,
    info?.type,
  )
  const { canWrite, writeTooltip } = useDatabaseTableOperationsAccess({
    permissionDeniedTooltip: t("You don't have permission to change indexes."),
  })
  const [search, setSearch] = useState('')
  const [createOpen, setCreateOpen] = useState(false)
  const [toDelete, setToDelete] = useState<MongoIndex | null>(null)
  const [ttlIndex, setTtlIndex] = useState<MongoIndex | null>(null)
  const [ttlText, setTtlText] = useState('')
  const sample = useMongoSchema(
    createOpen ? projectId : null,
    databaseId,
    collection,
    100,
    {},
    0,
  )
  const fields = useMemo(
    () => (sample.data ? schemaPaths(sample.data) : []),
    [sample.data],
  )

  const dropIndex = useDropMongoIndex(projectId, databaseId)
  const hideIndex = useHideMongoIndex(projectId, databaseId)
  const updateTtl = useUpdateMongoIndexTtl(projectId, databaseId)

  const { refetch: refetchIndexes, isFetching } = indexes
  const { refetch: refetchStats } = stats
  const refresh = useCallback(() => {
    void refetchIndexes()
    void refetchStats()
  }, [refetchIndexes, refetchStats])
  const openCreate = useCallback(() => setCreateOpen(true), [])

  useMongoCollectionHeaderSlot({
    searchPlaceholder: t('Search indexes...'),
    searchValue: search,
    onSearchChange: setSearch,
    createLabel: t('Create index'),
    onCreate: openCreate,
    createDisabled: !canWrite,
    createDisabledTooltip: writeTooltip,
    showRefresh: true,
    onRefresh: refresh,
    isRefreshing: isFetching,
  })

  const actions: IndexActions = {
    canWrite,
    writeTooltip,
    onHide: (index) => {
      hideIndex.mutate(
        { collection, name: index.name, hidden: !index.hidden },
        {
          onSuccess: () =>
            toast.success(
              index.hidden ? t('Index is visible again') : t('Index hidden'),
            ),
          onError: (error) =>
            toast.error(getErrorMessage(error, t('Failed to update index'))),
        },
      )
    },
    onTtl: (index) => {
      setTtlText(String(index.expireAfterSeconds ?? 0))
      setTtlIndex(index)
    },
    onCopy: (index) => {
      void navigator.clipboard
        .writeText(indexDefinition(index))
        .then(() => toast.success(t('Copied to clipboard')))
        .catch(() => toast.error(t('Failed to copy')))
    },
    onDelete: setToDelete,
  }

  const rows = (indexes.data ?? []).filter((index) =>
    matchesSearch(index, search),
  )
  const indexSizes = stats.data?.indexSizes ?? {}

  const handleDelete = async () => {
    if (!toDelete) return
    try {
      await dropIndex.mutateAsync({ collection, name: toDelete.name })
      toast.success(t('Index deleted'))
      setToDelete(null)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to delete index')))
    }
  }

  const ttlSeconds = Number(ttlText)
  const ttlValid =
    ttlText.trim() !== '' && Number.isInteger(ttlSeconds) && ttlSeconds >= 0

  const handleTtl = async () => {
    if (!ttlIndex || !ttlValid) return
    try {
      await updateTtl.mutateAsync({
        collection,
        name: ttlIndex.name,
        expireAfterSeconds: ttlSeconds,
      })
      toast.success(t('Time to live updated'))
      setTtlIndex(null)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to update index')))
    }
  }

  let body: ReactNode
  if (indexes.isLoading) {
    body = (
      <div className="flex h-full items-center justify-center text-[13px] text-muted-foreground">
        {t('Loading indexes…')}
      </div>
    )
  } else if (indexes.error) {
    body = (
      <div className="flex h-full flex-col items-center justify-center px-6 py-12 text-center">
        <p className="text-[15px] font-medium">
          {t('Indexes could not be loaded')}
        </p>
        <p className="mt-2 max-w-md text-[13px] text-muted-foreground">
          {getErrorMessage(indexes.error)}
        </p>
        <Button
          size="sm"
          variant="outline"
          className="mt-4 h-9"
          onClick={refresh}
        >
          {t('Retry')}
        </Button>
      </div>
    )
  } else if (rows.length === 0) {
    // Time series collections have no default _id index, so the list can be
    // empty without a search.
    body = search.trim() ? (
      <div className="flex h-full flex-col items-center justify-center px-6 py-12 text-center">
        <p className="text-[15px] font-medium">
          {t('No indexes match your search')}
        </p>
        <p className="mt-2 max-w-sm text-[13px] text-muted-foreground">
          {t('Try adjusting or clearing your search.')}
        </p>
      </div>
    ) : (
      <div className="flex h-full flex-col items-center justify-center px-6 py-12 text-center">
        <p className="text-[15px] font-medium">{t('No indexes yet')}</p>
        <p className="mt-2 max-w-sm text-[13px] text-muted-foreground">
          {t('Create an index to speed up queries on this collection.')}
        </p>
      </div>
    )
  } else {
    body = (
      <div className="px-4 py-4 sm:px-6">
        <div className="overflow-x-auto rounded-lg border border-border">
          <Table>
            <TableHeader>
              <TableRow className="border-b border-border hover:bg-transparent">
                {[t('Name'), t('Keys'), t('Type'), t('Size'), t('Options')].map(
                  (label) => (
                    <TableHead
                      key={label}
                      className="px-4 py-3 text-[12px] font-semibold tracking-wider whitespace-nowrap text-muted-foreground uppercase"
                    >
                      {label}
                    </TableHead>
                  ),
                )}
                <TableHead className="w-12 px-2 py-3" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((index) => {
                const isDefault =
                  index.name === DEFAULT_INDEX || index.kind === 'clustered'
                const size = indexSizes[index.name]
                return (
                  <ContextMenu key={index.name}>
                    <ContextMenuTrigger asChild>
                      <TableRow
                        className={cn(
                          'group',
                          index.hidden && 'text-muted-foreground',
                        )}
                      >
                        <TableCell className="px-4 py-3">
                          <div className="flex items-center gap-2">
                            <Key className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                            <code className="font-mono text-[12px]">
                              {index.name}
                            </code>
                            {isDefault ? (
                              <Badge
                                variant="info"
                                className="shrink-0 text-[10px]"
                              >
                                {t('Default')}
                              </Badge>
                            ) : null}
                            {index.hidden ? (
                              <Badge
                                variant="warning"
                                className="shrink-0 text-[10px]"
                              >
                                {t('Hidden')}
                              </Badge>
                            ) : null}
                          </div>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <div className="flex flex-wrap gap-1.5">
                            {index.key.map((part) => (
                              <KeyChip key={part.field} {...part} />
                            ))}
                          </div>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <Badge
                            variant="outline"
                            className="text-[11px] font-medium"
                          >
                            {t(KIND_LABELS[index.kind])}
                          </Badge>
                        </TableCell>
                        <TableCell className="px-4 py-3 text-[12px] whitespace-nowrap tabular-nums">
                          {size === undefined ? '-' : formatBinaryBytes(size)}
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <div className="flex flex-wrap gap-1.5">
                            {index.unique ? (
                              <Property>{t('Unique')}</Property>
                            ) : null}
                            {index.sparse ? (
                              <Property>{t('Sparse')}</Property>
                            ) : null}
                            {index.expireAfterSeconds !== null ? (
                              <Property>
                                {t('TTL')}{' '}
                                {formatDuration(index.expireAfterSeconds, t)}
                              </Property>
                            ) : null}
                            {index.partialFilterExpression ? (
                              <Property
                                tooltip={formatInline(
                                  index.partialFilterExpression,
                                  400,
                                )}
                              >
                                {t('Partial')}
                              </Property>
                            ) : null}
                            {index.collation ? (
                              <Property
                                tooltip={formatInline(index.collation, 400)}
                              >
                                {t('Collation')}{' '}
                                {String(index.collation.locale ?? '')}
                              </Property>
                            ) : null}
                            {index.weights ? (
                              <Property
                                tooltip={formatInline(index.weights, 400)}
                              >
                                {t('Weights')}
                              </Property>
                            ) : null}
                            {index.wildcardProjection ? (
                              <Property
                                tooltip={formatInline(
                                  index.wildcardProjection,
                                  400,
                                )}
                              >
                                {t('Projection')}
                              </Property>
                            ) : null}
                          </div>
                        </TableCell>
                        <TableCell className="w-12 px-2 py-2 text-end">
                          <DropdownMenu>
                            <DropdownMenuTrigger asChild>
                              <RowActionsMenuTrigger />
                            </DropdownMenuTrigger>
                            <DropdownMenuContent align="end">
                              <IndexMenuItems
                                index={index}
                                actions={actions}
                                Item={DropdownMenuItem}
                                Separator={DropdownMenuSeparator}
                              />
                            </DropdownMenuContent>
                          </DropdownMenu>
                        </TableCell>
                      </TableRow>
                    </ContextMenuTrigger>
                    <ContextMenuContent>
                      <IndexMenuItems
                        index={index}
                        actions={actions}
                        Item={ContextMenuItem}
                        Separator={ContextMenuSeparator}
                      />
                    </ContextMenuContent>
                  </ContextMenu>
                )
              })}
            </TableBody>
          </Table>
        </div>
        <p className="mt-3 text-[12px] text-muted-foreground">
          {t(
            'Hide an index before you delete it: queries stop using it, and unhiding brings it back at once without a rebuild.',
          )}
        </p>
      </div>
    )
  }

  return (
    <TooltipProvider delayDuration={0}>
      <div className="min-h-0 flex-1 overflow-y-auto">{body}</div>

      <MongoIndexDrawer
        open={createOpen}
        onOpenChange={setCreateOpen}
        projectId={projectId}
        databaseId={databaseId}
        collection={collection}
        fields={fields}
      />

      <ConfirmActionDialog
        open={toDelete !== null}
        onOpenChange={(open) => !open && setToDelete(null)}
        title={t('Delete index')}
        description={
          <>
            {t('Are you sure you want to delete')}{' '}
            <strong>{toDelete?.name}</strong>?{' '}
            {t(
              'Queries that use it fall back to other indexes or a collection scan.',
            )}
          </>
        }
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={() => void handleDelete()}
        isConfirming={dropIndex.isPending}
      />

      <Dialog
        open={ttlIndex !== null}
        onOpenChange={(open) => !open && setTtlIndex(null)}
      >
        <DialogContent className="p-0 sm:max-w-md">
          <DialogHeader className="px-6 pt-6 pb-4 text-start">
            <DialogTitle>{t('Update time to live')}</DialogTitle>
            <DialogDescription className="mt-2 text-[13px]">
              {t(
                'Documents are deleted once the indexed date is older than this. The change applies without rebuilding the index.',
              )}
            </DialogDescription>
          </DialogHeader>
          <div className="border-t border-border" />
          <form
            className="space-y-2 px-6 pt-4 pb-4"
            onSubmit={(event) => {
              event.preventDefault()
              void handleTtl()
            }}
          >
            <Label
              htmlFor="mongo-index-ttl-update"
              className="text-[12px] font-medium"
            >
              {t('Expire after')}
            </Label>
            <div className="relative">
              <Input
                id="mongo-index-ttl-update"
                value={ttlText}
                onChange={(event) => setTtlText(event.target.value)}
                inputMode="numeric"
                className="h-9 pe-20 font-mono text-[13px]"
                autoFocus
              />
              <span className="pointer-events-none absolute end-3 top-[9px] text-[12px] text-muted-foreground">
                {t('seconds')}
              </span>
            </div>
            <p className="text-[12px] text-muted-foreground">
              {ttlValid
                ? formatDuration(ttlSeconds, t)
                : t('Enter a whole number of seconds.')}
            </p>
          </form>
          <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
            <Button
              variant="outline"
              onClick={() => setTtlIndex(null)}
              disabled={updateTtl.isPending}
            >
              {t('Cancel')}
            </Button>
            <Button
              onClick={() => void handleTtl()}
              disabled={!ttlValid || updateTtl.isPending}
            >
              {t('Update')}
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </TooltipProvider>
  )
}
