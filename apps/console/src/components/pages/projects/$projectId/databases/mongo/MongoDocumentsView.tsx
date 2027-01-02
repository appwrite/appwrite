import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  AlertCircle,
  Braces,
  Code,
  FileDown,
  Filter,
  FileUp,
  List,
  Pencil,
  Plus,
  Table2,
  Trash2,
} from 'lucide-react'
import { toast } from 'sonner'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { Pagination } from '@/components/global/shared/Pagination'
import { RefreshButton } from '@/components/global/shared/RefreshButton'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { FiltersPopover } from '@/components/global/shared/FiltersPopover'
import { ToolbarCountBadge } from '@/components/global/shared/ToolbarCountBadge'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  buildFilterQueryString,
  compactFilterKeysEqual,
  queryParamToMap,
  type CompactFilterKey,
} from '@/lib/table-filters'
import {
  useDeleteMongoDocuments,
  useMongoCollection,
  useMongoDocuments,
  useMongoDocumentsCount,
  useMongoSchema,
} from '@/lib/react-query/hooks'
import { useProject } from '@/lib/react-query/hooks/projects'
import {
  serviceHeaderFiltersButton,
  serviceHeaderFiltersLabel,
} from '../../shared/service-header-container'
import {
  MONGO_PAGE_SIZES,
  findCommand,
  type MongoCommand,
} from '@/lib/mongo/commands'
import {
  formatShell,
  formatShellKey,
  numberValue,
  parseShellDocument,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { analyzeSchema, schemaPaths } from '@/lib/mongo/schema'
import {
  mongoConditionsFromFilter,
  mongoFilterColumns,
  mongoFilterFromConditions,
} from '@/lib/mongo/filter-conditions'
import {
  hasMongoQueryOptions,
  mongoDocumentsRequest,
  mongoQueryTotal,
  type MongoDocumentView,
  type MongoDocumentsSearch,
} from '@/lib/mongo/documents-search'
import { useDatabaseTableOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { useDatabaseTableRowsFullscreen } from '../_components/DatabaseTableRowsFullscreenContext'
import { DatabaseRowsFullscreenToggle } from '../_components/DatabaseRowsFullscreenToggle'
import { DatabaseRowsFullscreenShell } from '../_components/DatabaseRowsFullscreenShell'
import { useMongoCollectionHeaderSlot } from './_components/MongoCollectionHeaderSlotContext'
import {
  MongoQueryBar,
  mongoQuerySearchFromDraft,
  type MongoQueryDraft,
} from './_components/MongoQueryBar'
import {
  MongoDocumentJsonList,
  MongoDocumentList,
  MongoDocumentsTable,
  mongoDocumentKey,
  type MongoDocumentActions,
  type MongoSortState,
} from './_components/MongoDocumentsResults'
import {
  MongoDocumentEditorDialog,
  type MongoDocumentEditorState,
} from './_components/MongoDocumentEditorDialog'
import { MongoBulkWriteDialog } from './_components/MongoBulkWriteDialog'
import { MongoExplainDialog } from './_components/MongoExplainDialog'
import {
  MongoExportDialog,
  MongoImportDialog,
} from './_components/MongoTransferDialogs'

const VIEW_OPTIONS: {
  value: MongoDocumentView
  label: string
  icon: typeof List
}[] = [
  { value: 'list', label: 'List', icon: List },
  { value: 'json', label: 'JSON', icon: Braces },
  { value: 'table', label: 'Table', icon: Table2 },
]

/** The sort column when the query sorts on exactly one field. */
function singleSort(sort: EJsonObject | undefined): MongoSortState {
  if (!sort) return null
  const entries = Object.entries(sort)
  if (entries.length !== 1) return null
  const [field, value] = entries[0]
  const direction = numberValue(value as EJson)
  return direction === 1 || direction === -1 ? { field, direction } : null
}

const QUERY_FIELD_LABELS: Record<string, string> = {
  filter: 'Filter',
  project: 'Projection',
  sort: 'Sort',
  collation: 'Collation',
  hint: 'Hint',
}

/** Documents sampled for the Filters field list. */
const FILTER_FIELDS_SAMPLE_SIZE = 100
const NO_FILTER: EJsonObject = {}

/** The URL fields that make up the query itself. */
const QUERY_KEYS = [
  'filter',
  'project',
  'sort',
  'collation',
  'hint',
  'skip',
  'limit',
  'maxTimeMS',
  'page',
] as const

function sameQuery(a: MongoDocumentsSearch, b: MongoDocumentsSearch): boolean {
  return QUERY_KEYS.every(
    (key) => (a[key] ?? undefined) === (b[key] ?? undefined),
  )
}

type MongoDocumentsViewProps = {
  projectId: string
  databaseId: string
  collection: string
  search: MongoDocumentsSearch
  onSearch: (
    search: MongoDocumentsSearch,
    options?: { replace?: boolean },
  ) => void
}

export function MongoDocumentsView({
  projectId,
  databaseId,
  collection,
  search,
  onSearch,
}: MongoDocumentsViewProps) {
  const t = useT()
  const request = useMemo(() => mongoDocumentsRequest(search), [search])
  const queryErrors = Object.entries(request.errors)
  const { collection: info } = useMongoCollection(
    projectId,
    databaseId,
    collection,
  )
  const isView = info?.type === 'view'
  const { canWrite, writeTooltip } = useDatabaseTableOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to change documents.",
    ),
  })
  const writeDisabledReason = isView
    ? t('Views are read-only. Change the documents in the source collection.')
    : !canWrite
      ? (writeTooltip ?? t("You don't have permission to change documents."))
      : undefined

  const runnable = queryErrors.length === 0
  const documentsQuery = useMongoDocuments(
    projectId,
    databaseId,
    runnable && !request.outOfRange ? collection : null,
    request.query,
  )
  const countQuery = useMongoDocumentsCount(
    projectId,
    databaseId,
    runnable ? collection : null,
    request.countFilter,
    request.countOptions,
  )
  const page = documentsQuery.data
  const documents = useMemo(() => page?.documents ?? [], [page])
  const total = mongoQueryTotal(countQuery.data?.count, request)
  const pageSchema = useMemo(() => analyzeSchema(documents), [documents])
  const fields = useMemo(() => schemaPaths(pageSchema), [pageSchema])
  const view = search.view ?? 'list'
  const sort = singleSort(request.query.sort)

  // ------------------------------------------------------------ selection --
  const [selected, setSelected] = useState<Map<string, EJson>>(() => new Map())
  const selectionKey = `${collection}|${JSON.stringify(search)}`
  useEffect(() => {
    setSelected(new Map())
  }, [selectionKey])

  const toggleDocument = useCallback((document: EJsonObject) => {
    setSelected((current) => {
      const next = new Map(current)
      const key = mongoDocumentKey(document)
      if (next.has(key)) next.delete(key)
      else next.set(key, document._id as EJson)
      return next
    })
  }, [])

  const toggleAll = useCallback(() => {
    setSelected((current) => {
      const allSelected = documents.every((document) =>
        current.has(mongoDocumentKey(document)),
      )
      if (allSelected) return new Map()
      return new Map(
        documents.map((document) => [
          mongoDocumentKey(document),
          document._id as EJson,
        ]),
      )
    })
  }, [documents])

  const selection = writeDisabledReason
    ? undefined
    : {
        selected: new Set(selected.keys()),
        onToggle: toggleDocument,
        onToggleAll: toggleAll,
      }

  // -------------------------------------------------------------- dialogs --
  const [editorOpen, setEditorOpen] = useState(false)
  const [editorState, setEditorState] = useState<MongoDocumentEditorState>({
    mode: 'insert',
  })
  const [bulkKind, setBulkKind] = useState<'update' | 'delete' | null>(null)
  const [exportOpen, setExportOpen] = useState(false)
  const [importOpen, setImportOpen] = useState(false)
  const [deleteTarget, setDeleteTarget] = useState<EJsonObject | null>(null)
  const [deleteSelectedOpen, setDeleteSelectedOpen] = useState(false)
  const [explainCommand, setExplainCommand] = useState<MongoCommand | null>(
    null,
  )
  const deleteDocuments = useDeleteMongoDocuments(
    projectId,
    databaseId,
    collection,
  )

  const openEditor = useCallback((state: MongoDocumentEditorState) => {
    setEditorState(state)
    setEditorOpen(true)
  }, [])

  const openInsert = useCallback(
    () => openEditor({ mode: 'insert' }),
    [openEditor],
  )

  const actions: MongoDocumentActions = useMemo(
    () => ({
      onUpdate: (document) => openEditor({ mode: 'update', document }),
      onClone: (document) => {
        const { _id: _ignored, ...rest } = document
        openEditor({ mode: 'insert', documents: [rest] })
      },
      onCopy: (document) => {
        void navigator.clipboard
          .writeText(formatShell(document))
          .then(() => toast.success(t('Document copied')))
          .catch(() => toast.error(t('Failed to copy')))
      },
      onDelete: (document) => setDeleteTarget(document),
      writeDisabledReason,
    }),
    [openEditor, t, writeDisabledReason],
  )

  // ---------------------------------------------------------------- query --
  const refresh = useCallback(() => {
    void documentsQuery.refetch()
    void countQuery.refetch()
  }, [countQuery, documentsQuery])

  const applyDraft = useCallback(
    (draft: MongoQueryDraft) => {
      const next: MongoDocumentsSearch = {
        ...mongoQuerySearchFromDraft(draft),
        pageSize: search.pageSize,
        view: search.view,
      }
      // Find on the query that is already showing reads it fresh.
      if (sameQuery(next, search)) refresh()
      else onSearch(next)
    },
    [onSearch, refresh, search],
  )

  const resetQuery = useCallback(() => {
    onSearch({ pageSize: search.pageSize, view: search.view })
  }, [onSearch, search.pageSize, search.view])

  // -------------------------------------------------------------- filters --
  // The filter text in the URL is the only filter. The Filters popover shows
  // it as conditions whenever it can, and writes it back from them.
  const parsedFilter = useMemo(() => {
    try {
      return mongoConditionsFromFilter(parseShellDocument(search.filter ?? ''))
    } catch {
      return null
    }
  }, [search.filter])
  const customFilter = parsedFilter === null
  const [filtersOpen, setFiltersOpen] = useState(false)
  // Field names come from a sample, read the first time the popover opens.
  const [sampleFields, setSampleFields] = useState(false)
  const fieldsSample = useMongoSchema(
    projectId,
    databaseId,
    sampleFields ? collection : null,
    FILTER_FIELDS_SAMPLE_SIZE,
    NO_FILTER,
    0,
  )
  const filterColumns = useMemo(
    () =>
      mongoFilterColumns(
        fieldsSample.data ?? pageSchema,
        parsedFilter?.fieldTypes,
      ),
    [fieldsSample.data, pageSchema, parsedFilter],
  )
  const filterMap = useMemo(
    () =>
      new Map(
        (parsedFilter?.conditions ?? []).map((condition) => [
          condition,
          buildFilterQueryString(condition.o, condition.c, condition.v),
        ]),
      ),
    [parsedFilter],
  )
  const { project } = useProject(projectId)

  const applyConditions = useCallback(
    (conditions: CompactFilterKey[]) => {
      const filter = mongoFilterFromConditions(conditions, filterColumns)
      onSearch({
        ...search,
        filter:
          Object.keys(filter).length > 0 ? formatShell(filter, 0) : undefined,
        page: undefined,
      })
    },
    [filterColumns, onSearch, search],
  )

  const handleApplyFilter = useCallback(
    (
      condition: CompactFilterKey,
      _query: string,
      replace?: CompactFilterKey,
    ) => {
      const kept = (parsedFilter?.conditions ?? []).filter(
        (current) => !replace || !compactFilterKeysEqual(current, replace),
      )
      applyConditions([...kept, condition])
    },
    [applyConditions, parsedFilter],
  )

  const handleRemoveFilter = useCallback(
    (condition: CompactFilterKey) => {
      applyConditions(
        (parsedFilter?.conditions ?? []).filter(
          (current) => !compactFilterKeysEqual(current, condition),
        ),
      )
    },
    [applyConditions, parsedFilter],
  )

  const handleClearFilters = useCallback(
    () => applyConditions([]),
    [applyConditions],
  )

  // A saved filter holds the popover's own conditions.
  const handleApplySavedFilter = useCallback(
    (query: string | undefined) => {
      applyConditions(Array.from(queryParamToMap(query).keys()))
    },
    [applyConditions],
  )

  const handleFiltersOpenChange = useCallback((open: boolean) => {
    setFiltersOpen(open)
    if (open) setSampleFields(true)
  }, [])

  // ------------------------------------------------------- advanced query --
  // What the text query holds that the Filters popover does not show.
  const advancedCount =
    (customFilter ? 1 : 0) +
    [search.project, search.sort, search.collation, search.hint].filter(
      (value) => value?.trim(),
    ).length +
    [search.skip, search.limit, search.maxTimeMS].filter(Boolean).length
  const [advancedOpen, setAdvancedOpen] = useState(
    () => customFilter || hasMongoQueryOptions(search),
  )
  // A filter the popover cannot show can only be read and changed as text.
  useEffect(() => {
    if (customFilter) setAdvancedOpen(true)
  }, [customFilter])

  const handleExplain = useCallback(
    (draft: MongoQueryDraft) => {
      // Explain the first page exactly as the Data Explorer reads it.
      const draftRequest = mongoDocumentsRequest({
        ...mongoQuerySearchFromDraft(draft),
        pageSize: search.pageSize,
      })
      setExplainCommand(findCommand(collection, draftRequest.query))
    },
    [collection, search.pageSize],
  )

  const handleSort = useCallback(
    (field: string) => {
      const next = sort?.field !== field ? 1 : sort.direction === 1 ? -1 : null
      onSearch({
        ...search,
        sort:
          next === null ? undefined : `{ ${formatShellKey(field)}: ${next} }`,
        page: undefined,
      })
    },
    [onSearch, search, sort],
  )

  const { rowsFullscreen, toggleRowsFullscreen } =
    useDatabaseTableRowsFullscreen()

  // Refresh, full screen and insert sit in the results toolbar, so the
  // header keeps no toolbar row of its own.
  useMongoCollectionHeaderSlot({})

  const handleDeleteOne = async () => {
    if (!deleteTarget) return
    try {
      await deleteDocuments.mutateAsync([deleteTarget._id as EJson])
      toast.success(t('Document deleted'))
      setDeleteTarget(null)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to delete document')))
    }
  }

  const handleDeleteSelected = async () => {
    const ids = [...selected.values()]
    try {
      const result = await deleteDocuments.mutateAsync(ids)
      toast.success(
        result.n === 1
          ? t('1 document deleted')
          : t('{count} documents deleted').replace(
              '{count}',
              result.n.toLocaleString(getIntlLocale()),
            ),
      )
      setSelected(new Map())
      setDeleteSelectedOpen(false)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to delete documents')))
    }
  }

  // ---------------------------------------------------------------- views --
  const filtered = Boolean(search.filter?.trim())
  const loadingFirstPage =
    runnable && !request.outOfRange && !page && documentsQuery.isFetching
  const showEmptyCollection =
    !filtered &&
    !loadingFirstPage &&
    page &&
    documents.length === 0 &&
    request.page === 1

  const toolbarButton = (
    label: string,
    icon: typeof List,
    onClick: () => void,
    disabledReason?: string,
  ) => {
    const Icon = icon
    // Icon only until the toolbar is wide enough for every label on one line.
    return (
      <Tooltip>
        <TooltipTrigger asChild>
          <span className="inline-flex">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 w-8 gap-1.5 px-0 text-[13px] @[72rem]:w-auto @[72rem]:px-2.5"
              onClick={onClick}
              disabled={Boolean(disabledReason)}
              aria-label={label}
            >
              <Icon className="h-3.5 w-3.5" />
              <span className="hidden @[72rem]:inline">{label}</span>
            </Button>
          </span>
        </TooltipTrigger>
        <TooltipContent side="bottom" className="max-w-xs text-xs">
          {disabledReason ?? label}
        </TooltipContent>
      </Tooltip>
    )
  }

  // Continues the Filters button: [ Filters 2 | × | Advanced ].
  const advancedLabel = advancedOpen
    ? t('Hide the query editor')
    : t('Write the query as text, with projection, sort and other options')
  const advancedToggle = (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="sm"
          aria-pressed={advancedOpen}
          aria-label={t('Advanced')}
          onClick={() => setAdvancedOpen((open) => !open)}
          className={cn(
            'border-border bg-transparent text-[13px] text-muted-foreground hover:bg-accent hover:text-foreground',
            'aria-pressed:bg-accent aria-pressed:text-foreground',
            'dark:aria-pressed:bg-accent dark:aria-pressed:text-foreground',
            'aria-pressed:hover:bg-accent aria-pressed:hover:text-foreground',
            serviceHeaderFiltersButton,
            'h-8 rounded-s-none border-s-0 @[560px]:gap-0 @[560px]:px-2.5 @[48rem]:gap-1.5 @[48rem]:px-3',
          )}
        >
          <Code className="h-3.5 w-3.5 shrink-0" />
          <span className="sr-only @[48rem]:not-sr-only">{t('Advanced')}</span>
          {advancedCount > 0 && !advancedOpen ? (
            <ToolbarCountBadge
              count={advancedCount}
              placement="inline"
              inlineTone="emphasis"
            />
          ) : null}
        </Button>
      </TooltipTrigger>
      <TooltipContent side="bottom" className="max-w-xs text-xs">
        {advancedLabel}
      </TooltipContent>
    </Tooltip>
  )

  const summaryText =
    total === null
      ? countQuery.isFetching
        ? null
        : t('Count unavailable')
      : total === 1
        ? t('1 document')
        : t('{count} documents').replace('{count}', total.toLocaleString(getIntlLocale()))

  const results = (
    <div className="flex h-full min-h-0 flex-1 flex-col overflow-hidden">
      <TooltipProvider delayDuration={0}>
        <div className="@container flex shrink-0 flex-wrap items-center gap-2 border-b border-border px-4 py-2 sm:px-6">
          {customFilter ? (
            <div className="inline-flex shrink-0 items-stretch">
              <Tooltip>
                <TooltipTrigger asChild>
                  <span className="inline-flex">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      disabled
                      className={cn(
                        'rounded-e-none border-border bg-transparent text-[13px] text-muted-foreground',
                        serviceHeaderFiltersButton,
                        'h-8',
                      )}
                    >
                      <Filter className="h-3.5 w-3.5 shrink-0" />
                      <span className={serviceHeaderFiltersLabel}>
                        {t('Filters')}
                      </span>
                    </Button>
                  </span>
                </TooltipTrigger>
                <TooltipContent side="bottom" className="max-w-xs text-xs">
                  {t(
                    'This filter uses operators the filter list cannot show. Edit it in Advanced.',
                  )}
                </TooltipContent>
              </Tooltip>
              {advancedToggle}
            </div>
          ) : (
            <FiltersPopover
              open={filtersOpen}
              onOpenChange={handleFiltersOpenChange}
              columns={filterColumns}
              filterMap={filterMap}
              onApplyFilter={handleApplyFilter}
              onRemoveFilter={handleRemoveFilter}
              onClearAll={handleClearFilters}
              onApplyQuery={handleApplySavedFilter}
              filterScope={`mongo.documents.${databaseId}.${collection}`}
              resourceLabel="documents"
              teamId={project?.teamId}
              triggerClassName="h-8"
              afterTrigger={advancedToggle}
            />
          )}
          <div className="mx-1 h-5 w-px bg-border" aria-hidden />
          {toolbarButton(
            t('Import'),
            FileUp,
            () => setImportOpen(true),
            writeDisabledReason,
          )}
          {toolbarButton(
            t('Export'),
            FileDown,
            () => setExportOpen(true),
            documents.length ? undefined : t('No documents to export.'),
          )}
          {toolbarButton(
            t('Update'),
            Pencil,
            () => setBulkKind('update'),
            writeDisabledReason,
          )}
          {toolbarButton(
            t('Delete'),
            Trash2,
            () => setBulkKind('delete'),
            writeDisabledReason,
          )}
          <div className="ms-auto flex items-center gap-3">
            {/* The pagination bar shows the count when this has no room. */}
            <span className="hidden text-[12px] text-muted-foreground tabular-nums @[62rem]:inline">
              {summaryText}
              {page && summaryText ? <span className="mx-1.5">·</span> : null}
              {page ? `${page.durationMs.toLocaleString(getIntlLocale())} ms` : null}
            </span>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={view}
              onValueChange={(next) => {
                if (next)
                  onSearch(
                    { ...search, view: next as MongoDocumentView },
                    { replace: true },
                  )
              }}
              aria-label={t('Document view')}
            >
              {VIEW_OPTIONS.map(({ value, label, icon: Icon }) => (
                <Tooltip key={value}>
                  <TooltipTrigger asChild>
                    <ToggleGroupItem
                      value={value}
                      aria-label={t(label)}
                      className="h-8 w-8 px-0"
                    >
                      <Icon className="h-3.5 w-3.5" />
                    </ToggleGroupItem>
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="text-xs">
                    {t(label)}
                  </TooltipContent>
                </Tooltip>
              ))}
            </ToggleGroup>
            <div className="flex items-center gap-2">
              <RefreshButton
                onClick={refresh}
                isRefreshing={
                  documentsQuery.isFetching || countQuery.isFetching
                }
                className="h-8 w-8"
                iconClassName="h-3.5 w-3.5"
              />
              <DatabaseRowsFullscreenToggle
                active={rowsFullscreen}
                onToggle={toggleRowsFullscreen}
                className="h-8 w-8"
              />
              {isView ? null : (
                <Tooltip>
                  <TooltipTrigger asChild>
                    <span className="inline-flex">
                      <Button
                        type="button"
                        variant="brandCta"
                        size="sm"
                        className="h-8 w-8 gap-1.5 px-0 text-[13px] @[48rem]:w-auto @[48rem]:px-3"
                        onClick={openInsert}
                        disabled={Boolean(writeDisabledReason)}
                        aria-label={t('Insert document')}
                      >
                        <Plus className="h-3.5 w-3.5" />
                        <span className="hidden @[48rem]:inline">
                          {t('Insert document')}
                        </span>
                      </Button>
                    </span>
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="max-w-xs text-xs">
                    {writeDisabledReason ?? t('Insert document')}
                  </TooltipContent>
                </Tooltip>
              )}
            </div>
          </div>
        </div>
      </TooltipProvider>
      {advancedOpen ? (
        <MongoQueryBar
          search={search}
          fields={fields}
          isFetching={documentsQuery.isFetching}
          onApply={applyDraft}
          onReset={resetQuery}
          onExplain={handleExplain}
        />
      ) : null}

      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-4 sm:px-6">
        {queryErrors.length > 0 ? (
          <Alert variant="destructive">
            <AlertCircle className="h-4 w-4" />
            <AlertTitle>{t('The query could not be read')}</AlertTitle>
            <AlertDescription className="space-y-0.5 text-[13px]">
              {queryErrors.map(([field, message]) => (
                <p key={field}>
                  <span className="font-medium">
                    {t(QUERY_FIELD_LABELS[field] ?? field)}:
                  </span>{' '}
                  {message}
                </p>
              ))}
            </AlertDescription>
          </Alert>
        ) : documentsQuery.error && !page ? (
          <Alert variant="destructive">
            <AlertCircle className="h-4 w-4" />
            <AlertTitle>{t('The query failed')}</AlertTitle>
            <AlertDescription className="text-[13px]">
              {getErrorMessage(documentsQuery.error)}
            </AlertDescription>
          </Alert>
        ) : loadingFirstPage ? (
          <p className="py-12 text-center text-[13px] text-muted-foreground">
            {t('Loading documents…')}
          </p>
        ) : showEmptyCollection ? (
          <div className="mx-auto flex max-w-md flex-col items-center py-16 text-center">
            <p className="text-[15px] font-semibold">
              {isView
                ? t('This view returns no documents')
                : t('No documents yet')}
            </p>
            <p className="mt-1 text-[13px] text-muted-foreground">
              {isView
                ? t(
                    'Its pipeline matches nothing in the source collection right now.',
                  )
                : t('Insert a document, or import a JSON or CSV file.')}
            </p>
            {!isView ? (
              <div className="mt-4 flex gap-2">
                <Button
                  size="sm"
                  className="h-8 text-[13px]"
                  onClick={openInsert}
                  disabled={Boolean(writeDisabledReason)}
                >
                  {t('Insert document')}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  className="h-8 text-[13px]"
                  onClick={() => setImportOpen(true)}
                  disabled={Boolean(writeDisabledReason)}
                >
                  {t('Import file')}
                </Button>
              </div>
            ) : null}
          </div>
        ) : documents.length === 0 ? (
          <div className="mx-auto flex max-w-md flex-col items-center py-16 text-center">
            <p className="text-[15px] font-semibold">
              {t('No documents match this query')}
            </p>
            <p className="mt-1 text-[13px] text-muted-foreground">
              {t(
                'Change the filter, or reset the query to see every document.',
              )}
            </p>
            <Button
              size="sm"
              variant="outline"
              className="mt-4 h-8 text-[13px]"
              onClick={resetQuery}
            >
              {t('Reset query')}
            </Button>
          </div>
        ) : view === 'json' ? (
          <MongoDocumentJsonList
            documents={documents}
            actions={actions}
            selection={selection}
          />
        ) : view === 'table' ? (
          <MongoDocumentsTable
            documents={documents}
            actions={actions}
            selection={selection}
            sort={sort}
            onSort={handleSort}
          />
        ) : (
          <MongoDocumentList
            documents={documents}
            actions={actions}
            selection={selection}
          />
        )}
        {page?.truncated ? (
          <p className="mt-3 text-[12px] text-muted-foreground">
            {t(
              'Some documents on this page were too large to show in full. Use a projection to read fewer fields.',
            )}
          </p>
        ) : null}
      </div>

      <div className="h-[54px] shrink-0 border-t border-border bg-background">
        <div className="@container flex h-full items-center px-4 sm:px-6">
          <Pagination
            currentPage={request.page}
            totalItems={total ?? 0}
            totalKnown={total !== null}
            hasNextPage={
              // A full page suggests another one; a known count can say it is the last.
              documents.length === request.pageSize &&
              (total === null || request.page * request.pageSize < total)
            }
            pageSize={request.pageSize}
            pageSizeOptions={[...MONGO_PAGE_SIZES]}
            onPageChange={(next) =>
              onSearch({ ...search, page: next > 1 ? next : undefined })
            }
            onPageSizeChange={(size) =>
              onSearch({ ...search, pageSize: size, page: undefined })
            }
            itemLabel="documents"
            className="mt-0 h-full min-h-0 w-full border-0 py-0"
            scrollToTopOnPageChange={false}
          />
        </div>
      </div>
    </div>
  )

  return (
    <>
      <DatabaseRowsFullscreenShell
        active={rowsFullscreen}
        onExit={toggleRowsFullscreen}
        hideExit
      >
        {results}
      </DatabaseRowsFullscreenShell>

      {selected.size > 0 ? (
        <div className="fixed inset-x-0 bottom-4 z-50 mx-auto w-fit max-w-[calc(100dvw-2rem)]">
          <div className="mx-auto flex min-w-0 items-center justify-between gap-2 rounded-lg border border-border bg-background px-4 py-3 sm:min-w-[400px] sm:gap-3 sm:px-6">
            <Badge variant="secondary" className="h-6 px-2.5">
              {selected.size === 1
                ? t('1 document selected')
                : t('{count} documents selected').replace(
                    '{count}',
                    selected.size.toLocaleString(getIntlLocale()),
                  )}
            </Badge>
            <div className="flex items-center gap-2">
              <Button
                variant="ghost"
                size="sm"
                onClick={() => setSelected(new Map())}
                className="h-8 text-xs"
              >
                {t('Cancel')}
              </Button>
              <Button
                variant="destructive"
                size="sm"
                onClick={() => setDeleteSelectedOpen(true)}
                disabled={deleteDocuments.isPending}
                className="h-8 gap-2"
              >
                {t('Delete')}
              </Button>
            </div>
          </div>
        </div>
      ) : null}

      <MongoDocumentEditorDialog
        open={editorOpen}
        onOpenChange={setEditorOpen}
        projectId={projectId}
        databaseId={databaseId}
        collection={collection}
        state={editorState}
        fields={fields}
        updateDisabledReason={
          info?.type === 'timeseries'
            ? t(
                'MongoDB cannot replace a single document in a time series collection.',
              )
            : undefined
        }
      />
      <MongoBulkWriteDialog
        open={bulkKind !== null}
        onOpenChange={(open) => {
          if (!open) setBulkKind(null)
        }}
        projectId={projectId}
        databaseId={databaseId}
        collection={collection}
        kind={bulkKind ?? 'update'}
        initialFilter={search.filter ?? ''}
        fields={fields}
      />
      <MongoExportDialog
        open={exportOpen}
        onOpenChange={setExportOpen}
        projectId={projectId}
        databaseId={databaseId}
        collection={collection}
        query={{
          ...request.query,
          skip: request.skip || undefined,
          limit: request.limit,
        }}
        pageDocuments={documents}
        total={total}
      />
      <MongoImportDialog
        open={importOpen}
        onOpenChange={setImportOpen}
        projectId={projectId}
        databaseId={databaseId}
        collection={collection}
      />
      <MongoExplainDialog
        open={explainCommand !== null}
        onOpenChange={(open) => {
          if (!open) setExplainCommand(null)
        }}
        projectId={projectId}
        databaseId={databaseId}
        command={explainCommand}
      />
      <ConfirmActionDialog
        open={deleteTarget !== null}
        onOpenChange={(open) => {
          if (!open) setDeleteTarget(null)
        }}
        title={t('Delete document')}
        description={
          <>
            {t('Are you sure you want to delete the document with _id')}{' '}
            <code className="font-mono text-[12px]">
              {deleteTarget ? formatShell(deleteTarget._id as EJson) : ''}
            </code>
            ? {t('This action cannot be undone.')}
          </>
        }
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={() => void handleDeleteOne()}
        isConfirming={deleteDocuments.isPending}
      />
      <ConfirmActionDialog
        open={deleteSelectedOpen}
        onOpenChange={setDeleteSelectedOpen}
        title={
          selected.size === 1 ? t('Delete document') : t('Delete documents')
        }
        description={
          <>
            {selected.size === 1
              ? t('Are you sure you want to delete this document?')
              : t('Are you sure you want to delete {count} documents?').replace(
                  '{count}',
                  selected.size.toLocaleString(getIntlLocale()),
                )}{' '}
            {t('This action cannot be undone.')}
          </>
        }
        confirmLabel={t('Delete')}
        confirmVariant="destructive"
        onConfirm={() => void handleDeleteSelected()}
        isConfirming={deleteDocuments.isPending}
      />
    </>
  )
}
