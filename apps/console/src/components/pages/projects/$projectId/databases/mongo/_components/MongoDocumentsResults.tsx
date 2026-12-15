import { useMemo, type ReactNode } from 'react'
import {
  ArrowDown,
  ArrowUp,
  Copy,
  CopyPlus,
  Pencil,
  Trash2,
} from 'lucide-react'
import { cn } from '@/lib/utils'
import { Checkbox } from '@/components/ui/checkbox'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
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
import {
  BSON_TYPE_LABELS,
  bsonType,
  formatShell,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { useT } from '@/lib/i18n/translate'
import { MongoDocumentTree, MongoScalar } from './MongoValue'

/** A stable key for a document: its `_id` in canonical form. */
export function mongoDocumentKey(document: EJsonObject): string {
  return JSON.stringify(document._id ?? null)
}

export type MongoDocumentActions = {
  onUpdate: (document: EJsonObject) => void
  onCopy: (document: EJsonObject) => void
  onClone: (document: EJsonObject) => void
  onDelete: (document: EJsonObject) => void
  /** Why writes are off (no permission, a view, a busy database), if they are. */
  writeDisabledReason?: string
}

export type MongoDocumentSelection = {
  selected: ReadonlySet<string>
  onToggle: (document: EJsonObject) => void
  onToggleAll: () => void
}

/** Columns that hold a single field sort. */
export type MongoSortState = { field: string; direction: 1 | -1 } | null

function ActionButton({
  label,
  disabledReason,
  onClick,
  children,
}: {
  label: string
  disabledReason?: string
  onClick: () => void
  children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">
          <button
            type="button"
            aria-label={label}
            disabled={Boolean(disabledReason)}
            onClick={(event) => {
              event.stopPropagation()
              onClick()
            }}
            className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground disabled:cursor-not-allowed disabled:opacity-50"
          >
            {children}
          </button>
        </span>
      </TooltipTrigger>
      <TooltipContent side="top" className="max-w-xs text-xs">
        {disabledReason ?? label}
      </TooltipContent>
    </Tooltip>
  )
}

function DocumentActionsBar({
  document,
  actions,
  className,
}: {
  document: EJsonObject
  actions: MongoDocumentActions
  className?: string
}) {
  const t = useT()
  const reason = actions.writeDisabledReason
  return (
    <div className={cn('flex items-center gap-0.5', className)}>
      <ActionButton
        label={t('Update')}
        disabledReason={reason}
        onClick={() => actions.onUpdate(document)}
      >
        <Pencil className="h-3.5 w-3.5" />
      </ActionButton>
      <ActionButton
        label={t('Copy document')}
        onClick={() => actions.onCopy(document)}
      >
        <Copy className="h-3.5 w-3.5" />
      </ActionButton>
      <ActionButton
        label={t('Clone')}
        disabledReason={reason}
        onClick={() => actions.onClone(document)}
      >
        <CopyPlus className="h-3.5 w-3.5" />
      </ActionButton>
      <ActionButton
        label={t('Delete')}
        disabledReason={reason}
        onClick={() => actions.onDelete(document)}
      >
        <Trash2 className="h-3.5 w-3.5" />
      </ActionButton>
    </div>
  )
}

function DocumentFrame({
  document,
  actions,
  selection,
  children,
}: {
  document: EJsonObject
  actions: MongoDocumentActions
  selection?: MongoDocumentSelection
  children: ReactNode
}) {
  const t = useT()
  const key = mongoDocumentKey(document)
  const checked = selection?.selected.has(key) ?? false
  // A document is code, so its card reads left to right in every language and
  // the actions in its corner never cover the start of a line.
  return (
    <div
      dir="ltr"
      className={cn(
        'group relative rounded-lg border bg-card/50 transition-colors',
        checked
          ? 'border-foreground/30 bg-accent/40'
          : 'border-border hover:border-foreground/20',
      )}
    >
      <div className="flex items-start gap-3 px-4 py-3">
        {selection ? (
          <Checkbox
            checked={checked}
            onCheckedChange={() => selection.onToggle(document)}
            aria-label={t('Select document')}
            className="mt-[3px] shrink-0"
          />
        ) : null}
        <div className="min-w-0 flex-1 overflow-x-auto">{children}</div>
      </div>
      <DocumentActionsBar
        document={document}
        actions={actions}
        className="absolute end-2 top-2 rounded-md border border-border bg-background px-0.5 opacity-0 shadow-sm transition-opacity group-focus-within:opacity-100 group-hover:opacity-100"
      />
    </div>
  )
}

export function MongoDocumentList({
  documents,
  actions,
  selection,
}: {
  documents: EJsonObject[]
  actions: MongoDocumentActions
  selection?: MongoDocumentSelection
}) {
  return (
    <TooltipProvider delayDuration={0}>
      <div className="flex flex-col gap-2">
        {documents.map((document) => (
          <DocumentFrame
            key={mongoDocumentKey(document)}
            document={document}
            actions={actions}
            selection={selection}
          >
            <MongoDocumentTree document={document} />
          </DocumentFrame>
        ))}
      </div>
    </TooltipProvider>
  )
}

export function MongoDocumentJsonList({
  documents,
  actions,
  selection,
}: {
  documents: EJsonObject[]
  actions: MongoDocumentActions
  selection?: MongoDocumentSelection
}) {
  return (
    <TooltipProvider delayDuration={0}>
      <div className="flex flex-col gap-2">
        {documents.map((document) => (
          <DocumentFrame
            key={mongoDocumentKey(document)}
            document={document}
            actions={actions}
            selection={selection}
          >
            <CodeBlock
              code={formatShell(document)}
              language="javascript"
              variant="headless"
              surface="transparent"
              showCopy={false}
              className="text-[12px]"
            />
          </DocumentFrame>
        ))}
      </div>
    </TooltipProvider>
  )
}

const MAX_TABLE_COLUMNS = 60

/** Top-level fields in first-seen order, `_id` first. */
function tableColumns(documents: EJsonObject[]): string[] {
  const columns: string[] = []
  const seen = new Set<string>()
  const add = (field: string) => {
    if (seen.has(field) || columns.length >= MAX_TABLE_COLUMNS) return
    seen.add(field)
    columns.push(field)
  }
  if (documents.some((document) => '_id' in document)) add('_id')
  for (const document of documents) {
    for (const field of Object.keys(document)) add(field)
  }
  return columns
}

/** The most common BSON type in a column, shown under its name. */
function columnType(documents: EJsonObject[], field: string): string | null {
  const counts = new Map<string, number>()
  for (const document of documents) {
    if (!(field in document)) continue
    const type = bsonType(document[field] as EJson)
    counts.set(type, (counts.get(type) ?? 0) + 1)
  }
  let best: string | null = null
  let bestCount = 0
  for (const [type, count] of counts) {
    if (count > bestCount) {
      best = type
      bestCount = count
    }
  }
  if (!best) return null
  return counts.size > 1
    ? 'Mixed'
    : (BSON_TYPE_LABELS[best as keyof typeof BSON_TYPE_LABELS] ?? best)
}

export function MongoDocumentsTable({
  documents,
  actions,
  selection,
  sort,
  onSort,
}: {
  documents: EJsonObject[]
  actions: MongoDocumentActions
  selection?: MongoDocumentSelection
  sort: MongoSortState
  onSort: (field: string) => void
}) {
  const t = useT()
  const columns = useMemo(() => tableColumns(documents), [documents])
  const types = useMemo(
    () =>
      new Map(columns.map((column) => [column, columnType(documents, column)])),
    [columns, documents],
  )
  const allSelected =
    selection !== undefined &&
    documents.length > 0 &&
    documents.every((document) =>
      selection.selected.has(mongoDocumentKey(document)),
    )

  return (
    <TooltipProvider delayDuration={0}>
      <div className="min-w-0 overflow-x-auto rounded-lg border border-border">
        <Table>
          <TableHeader>
            <TableRow className="border-b border-border hover:bg-transparent">
              {selection ? (
                <TableHead className="w-10 px-4 py-3">
                  <Checkbox
                    checked={allSelected}
                    onCheckedChange={() => selection.onToggleAll()}
                    aria-label={t('Select all documents on this page')}
                  />
                </TableHead>
              ) : null}
              {columns.map((column) => {
                const active = sort?.field === column ? sort.direction : null
                const type = types.get(column)
                return (
                  <TableHead
                    key={column}
                    className="px-4 py-3 text-[12px] font-semibold tracking-wider whitespace-nowrap text-muted-foreground uppercase"
                    aria-sort={
                      active === 1
                        ? 'ascending'
                        : active === -1
                          ? 'descending'
                          : 'none'
                    }
                  >
                    <button
                      type="button"
                      onClick={() => onSort(column)}
                      className="inline-flex cursor-pointer flex-col items-start gap-0.5 text-start hover:text-foreground"
                    >
                      <span className="inline-flex items-center gap-1 normal-case">
                        <span
                          dir="ltr"
                          className="font-mono text-[12px] tracking-normal"
                        >
                          {column}
                        </span>
                        {active === 1 ? <ArrowUp className="h-3 w-3" /> : null}
                        {active === -1 ? (
                          <ArrowDown className="h-3 w-3" />
                        ) : null}
                      </span>
                      {type ? (
                        <span className="text-[10px] font-medium tracking-normal normal-case text-muted-foreground/80">
                          {t(type)}
                        </span>
                      ) : null}
                    </button>
                  </TableHead>
                )
              })}
              <TableHead className="w-0 px-4 py-3" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {documents.map((document) => {
              const key = mongoDocumentKey(document)
              const checked = selection?.selected.has(key) ?? false
              return (
                <TableRow
                  key={key}
                  data-state={checked ? 'selected' : undefined}
                  className={cn(
                    'group',
                    !actions.writeDisabledReason && 'cursor-pointer',
                  )}
                  onClick={() => {
                    if (!actions.writeDisabledReason) actions.onUpdate(document)
                  }}
                >
                  {selection ? (
                    <TableCell
                      className="w-10 px-4 py-3"
                      onClick={(event) => event.stopPropagation()}
                    >
                      <Checkbox
                        checked={checked}
                        onCheckedChange={() => selection.onToggle(document)}
                        aria-label={t('Select document')}
                      />
                    </TableCell>
                  ) : null}
                  {columns.map((column) => (
                    <TableCell
                      key={column}
                      className="max-w-[18rem] truncate px-4 py-3 font-mono text-[12px] whitespace-nowrap"
                    >
                      {/* A document without the field leaves its cell empty. */}
                      {column in document ? (
                        <MongoScalar
                          value={document[column] as EJson}
                          truncate={48}
                        />
                      ) : null}
                    </TableCell>
                  ))}
                  <TableCell className="w-0 px-2 py-1.5">
                    <DocumentActionsBar
                      document={document}
                      actions={actions}
                      className="opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100"
                    />
                  </TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      </div>
    </TooltipProvider>
  )
}
