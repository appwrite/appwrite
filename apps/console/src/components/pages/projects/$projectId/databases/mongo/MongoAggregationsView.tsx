import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { useNavigate } from '@tanstack/react-router'
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  Copy,
  CopyPlus,
  Eraser,
  FileJson,
  Layers,
  Loader2,
  MoreHorizontal,
  Play,
  Plus,
  Trash2,
  X,
} from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { cn } from '@/lib/utils'
import { usePlatform } from '@/hooks/use-keyboard-shortcuts'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { mongoNav } from '@/lib/mongo-database-routes'
import {
  previewablePipeline,
  useMongoAggregationPreview,
  useMongoCollections,
  useMongoSchema,
  useRunMongoAggregation,
} from '@/lib/react-query/hooks'
import {
  aggregateCommand,
  MONGO_STAGE_OPERATORS,
  MONGO_STAGE_TEMPLATES,
  MONGO_WRITE_STAGES,
  stageOperator,
} from '@/lib/mongo/commands'
import {
  formatShell,
  isEJsonObject,
  parseShell,
  parseShellArray,
  quoteShellString,
  toCanonical,
  toRelaxed,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { schemaPaths } from '@/lib/mongo/schema'
import { useMongoCollectionHeaderSlot } from './_components/MongoCollectionHeaderSlotContext'
import { MongoCodeEditor } from './_components/MongoCodeEditor'
import { MongoCreateCollectionDialog } from './_components/MongoCreateCollectionDialog'
import { MongoExplainDialog } from './_components/MongoExplainDialog'
import { MongoDocumentTree } from './_components/MongoValue'

const PREVIEW_LIMITS = [5, 10, 20] as const
const RUN_BATCH_SIZE = 100
const QUICK_STAGES = [
  '$match',
  '$group',
  '$sort',
  '$project',
  '$lookup',
  '$unwind',
] as const

type Stage = { id: number; operator: string; text: string; enabled: boolean }
type ParsedStage = {
  stage: Stage
  value: EJsonObject | null
  error: string | null
}

let nextStageId = 1
function newStage(operator = '$match', text?: string): Stage {
  return {
    id: nextStageId++,
    operator,
    text: text ?? MONGO_STAGE_TEMPLATES[operator] ?? '{}',
    enabled: true,
  }
}

function isWriteOperator(operator: string): boolean {
  return (MONGO_WRITE_STAGES as readonly string[]).includes(operator)
}

function storageKey(
  projectId: string,
  databaseId: string,
  collection: string,
): string {
  return `console.mongoPipeline.${projectId}.${databaseId}.${collection}`
}

function loadStages(key: string): Stage[] {
  try {
    const raw = sessionStorage.getItem(key)
    if (!raw) return []
    const saved = JSON.parse(raw) as {
      operator: string
      text: string
      enabled: boolean
    }[]
    return saved.map((item) => ({
      ...newStage(item.operator, item.text),
      enabled: item.enabled,
    }))
  } catch {
    return []
  }
}

function parseStage(stage: Stage, t: (text: string) => string): ParsedStage {
  try {
    const value = parseShell(stage.text)
    return { stage, value: { [stage.operator]: value }, error: null }
  } catch (error) {
    return {
      stage,
      value: null,
      error: getErrorMessage(error, t('Invalid stage')),
    }
  }
}

/** Stages from a pipeline array, for switching from text to stages. */
function stagesFromPipeline(
  pipeline: EJson[],
  t: (text: string) => string,
): Stage[] {
  return pipeline.map((item, index) => {
    const operator = stageOperator(item)
    if (!operator || !isEJsonObject(item)) {
      throw new Error(
        t(
          'Stage {number}: each stage is an object with one operator, such as { $match: {} }.',
        ).replace('{number}', String(index + 1)),
      )
    }
    return newStage(operator, formatShell(item[operator]))
  })
}

function shellPipeline(collection: string, pipeline: EJson[]): string {
  const body = formatShell(pipeline)
  return `db.getCollection(${quoteShellString(collection)}).aggregate(${body})`
}

function DocumentCard({
  document,
  className,
}: {
  document: EJsonObject
  className?: string
}) {
  return (
    <div
      className={cn(
        'overflow-auto rounded-lg border border-border bg-background px-3 py-2',
        className,
      )}
    >
      <MongoDocumentTree document={document} />
    </div>
  )
}

function StagePreview({
  projectId,
  databaseId,
  collection,
  pipeline,
  limit,
  blockedReason,
  label,
}: {
  projectId: string
  databaseId: string
  collection: string
  pipeline: EJson[] | null
  limit: number
  blockedReason: string | null
  label: string
}) {
  const t = useT()
  const preview = useMongoAggregationPreview(
    blockedReason ? null : projectId,
    databaseId,
    collection,
    blockedReason ? null : pipeline,
    limit,
  )
  const documents = preview.data?.documents ?? []
  let body: ReactNode
  if (blockedReason) {
    body = (
      <p className="py-6 text-center text-[12px] text-muted-foreground">
        {blockedReason}
      </p>
    )
  } else if (preview.error) {
    body = (
      <p className="py-3 text-[12px] break-words text-destructive">
        {getErrorMessage(preview.error)}
      </p>
    )
  } else if (!preview.data) {
    body = (
      <p className="py-6 text-center text-[12px] text-muted-foreground">
        {t('Loading preview…')}
      </p>
    )
  } else if (documents.length === 0) {
    body = (
      <p className="py-6 text-center text-[12px] text-muted-foreground">
        {t('No documents come out of this stage.')}
      </p>
    )
  } else {
    body = (
      <div className="flex gap-2 overflow-x-auto pb-1">
        {documents.map((document, index) => (
          <DocumentCard
            key={index}
            document={document}
            className="max-h-60 w-72 shrink-0"
          />
        ))}
      </div>
    )
  }
  return (
    <div
      className={cn(
        'min-w-0 space-y-2 transition-opacity',
        preview.isFetching && 'opacity-60',
      )}
    >
      <p className="text-[12px] text-muted-foreground">
        {label}
        {preview.data && !blockedReason ? (
          <span className="tabular-nums">
            {' '}
            ·{' '}
            {documents.length === 1
              ? t('1 document')
              : documents.length >= limit
                ? t('{count} documents (sample)').replace(
                    '{count}',
                    documents.length.toLocaleString(getIntlLocale()),
                  )
                : t('{count} documents').replace(
                    '{count}',
                    documents.length.toLocaleString(getIntlLocale()),
                  )}{' '}
            · {preview.data.durationMs.toLocaleString(getIntlLocale())} ms
          </span>
        ) : null}
      </p>
      {body}
    </div>
  )
}

function IconButton({
  label,
  onClick,
  disabled,
  children,
}: {
  label: string
  onClick: () => void
  disabled?: boolean
  children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="h-7 w-7"
            aria-label={label}
            disabled={disabled}
            onClick={onClick}
          >
            {children}
          </Button>
        </span>
      </TooltipTrigger>
      <TooltipContent side="top" className="text-xs">
        {label}
      </TooltipContent>
    </Tooltip>
  )
}

export function MongoAggregationsView({
  projectId,
  databaseId,
  collection,
}: {
  projectId: string
  databaseId: string
  collection: string
}) {
  const t = useT()
  const navigate = useNavigate()
  const { isMac } = usePlatform()
  const key = storageKey(projectId, databaseId, collection)
  const [stages, setStages] = useState<Stage[]>(() => loadStages(key))
  const [mode, setMode] = useState<'stages' | 'text'>('stages')
  const [text, setText] = useState('[]')
  const [autoPreview, setAutoPreview] = useState(true)
  const [limit, setLimit] = useState<number>(10)
  const [explainOpen, setExplainOpen] = useState(false)
  const [viewOpen, setViewOpen] = useState(false)
  const [confirmWrite, setConfirmWrite] = useState(false)
  const [results, setResults] = useState<{
    documents: EJsonObject[]
    durationMs: number
    writes: boolean
  } | null>(null)

  const { data: collections } = useMongoCollections(projectId, databaseId)
  const collectionNames = useMemo(
    () => (collections ?? []).map((item) => item.name),
    [collections],
  )
  const sample = useMongoSchema(projectId, databaseId, collection, 100, {}, 0)
  const fields = useMemo(
    () => (sample.data ? schemaPaths(sample.data) : []),
    [sample.data],
  )
  const runAggregation = useRunMongoAggregation(
    projectId,
    databaseId,
    collection,
  )

  useEffect(() => {
    try {
      sessionStorage.setItem(
        key,
        JSON.stringify(
          stages.map(({ operator, text: stageText, enabled }) => ({
            operator,
            text: stageText,
            enabled,
          })),
        ),
      )
    } catch {
      /* storage full or blocked: the pipeline stays in memory */
    }
  }, [key, stages])

  const parsed = useMemo(
    () => stages.map((stage) => parseStage(stage, t)),
    [stages, t],
  )

  /** The pipeline to run: enabled stages, or the text, parsed. */
  const pipeline = useMemo((): {
    value: EJson[] | null
    error: string | null
  } => {
    if (mode === 'text') {
      try {
        return { value: parseShellArray(text), error: null }
      } catch (error) {
        return { value: null, error: getErrorMessage(error) }
      }
    }
    const enabled = parsed.filter((item) => item.stage.enabled)
    const broken = enabled.find((item) => item.error)
    if (broken) {
      return {
        value: null,
        error: `${t('Stage {number}').replace('{number}', String(stages.indexOf(broken.stage) + 1))}: ${broken.error}`,
      }
    }
    return { value: enabled.map((item) => item.value as EJson), error: null }
  }, [mode, parsed, stages, t, text])

  const writeStage = useMemo(() => {
    const value = pipeline.value ?? []
    const index = value.findIndex((stage) =>
      isWriteOperator(stageOperator(stage) ?? ''),
    )
    if (index === -1) return null
    const stage = value[index]
    const operator = stageOperator(stage)!
    const target = isEJsonObject(stage) ? stage[operator] : null
    const name =
      typeof target === 'string'
        ? target
        : isEJsonObject(target) && typeof target.into === 'string'
          ? target.into
          : isEJsonObject(target) && typeof target.coll === 'string'
            ? target.coll
            : t('another collection')
    return { operator, name, last: index === value.length - 1 }
  }, [pipeline.value, t])

  const runError =
    pipeline.error ??
    (pipeline.value && pipeline.value.length === 0
      ? t('Add a stage to run the pipeline.')
      : null) ??
    (writeStage && !writeStage.last
      ? t('{operator} must be the last stage.').replace(
          '{operator}',
          writeStage.operator,
        )
      : null)

  // Previews follow the stages a moment after typing stops.
  const debouncedParsed = useDebouncedValue(parsed, 500)
  const debouncedText = useDebouncedValue(text, 500)

  const run = useCallback(async () => {
    if (!pipeline.value || runError) return
    try {
      const result = await runAggregation.mutateAsync({
        pipeline: pipeline.value,
        limit: RUN_BATCH_SIZE,
      })
      setResults(result)
      if (result.writes && writeStage) {
        toast.success(
          t('Pipeline ran. Results were written to {name}.').replace(
            '{name}',
            writeStage.name,
          ),
        )
      }
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to run the pipeline')))
    }
  }, [pipeline.value, runAggregation, runError, t, writeStage])

  const requestRun = useCallback(() => {
    if (writeStage) setConfirmWrite(true)
    else void run()
  }, [run, writeStage])

  const toText = () => {
    if (pipeline.error) {
      toast.error(pipeline.error)
      return
    }
    setText(formatShell(pipeline.value ?? []))
    setMode('text')
  }

  const toStages = () => {
    try {
      setStages(stagesFromPipeline(parseShellArray(text), t))
      setMode('stages')
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const updateStage = (id: number, patch: Partial<Stage>) =>
    setStages((current) =>
      current.map((stage) =>
        stage.id === id ? { ...stage, ...patch } : stage,
      ),
    )

  const changeOperator = (stage: Stage, operator: string) => {
    const untouched =
      stage.text.trim() === (MONGO_STAGE_TEMPLATES[stage.operator] ?? '').trim()
    updateStage(stage.id, {
      operator,
      text: untouched ? (MONGO_STAGE_TEMPLATES[operator] ?? '{}') : stage.text,
    })
  }

  const insertStage = (index: number, operator = '$match') =>
    setStages((current) => [
      ...current.slice(0, index),
      newStage(operator),
      ...current.slice(index),
    ])

  const moveStage = (index: number, delta: -1 | 1) =>
    setStages((current) => {
      const next = [...current]
      const [item] = next.splice(index, 1)
      next.splice(index + delta, 0, item)
      return next
    })

  const copyText = (value: string) => {
    void navigator.clipboard
      .writeText(value)
      .then(() => toast.success(t('Copied to clipboard')))
      .catch(() => toast.error(t('Failed to copy')))
  }

  const clearPipeline = () => {
    setStages([])
    setText('[]')
    setResults(null)
  }

  const viewReason =
    runError ?? (writeStage ? t('A view cannot include $out or $merge.') : null)

  const { isPending: running } = runAggregation
  useMongoCollectionHeaderSlot({})

  const explainCommandValue = useMemo(
    () =>
      explainOpen && pipeline.value
        ? aggregateCommand(collection, previewablePipeline(pipeline.value))
        : null,
    [collection, explainOpen, pipeline.value],
  )

  const viewInitial = useMemo(
    () =>
      viewOpen && pipeline.value
        ? { viewOn: collection, pipeline: formatShell(pipeline.value) }
        : undefined,
    [collection, pipeline.value, viewOpen],
  )

  const previewFor = (
    index: number,
  ): { pipeline: EJson[] | null; blocked: string | null } => {
    if (!autoPreview) return { pipeline: null, blocked: t('Previews are off.') }
    const item = debouncedParsed[index]
    if (!item || item.stage.id !== parsed[index]?.stage.id)
      return { pipeline: null, blocked: null }
    if (!item.stage.enabled)
      return { pipeline: null, blocked: t('This stage is off and is skipped.') }
    if (isWriteOperator(item.stage.operator)) {
      return {
        pipeline: null,
        blocked: t(
          '{operator} writes its input to a collection. It runs only when you run the pipeline.',
        ).replace('{operator}', item.stage.operator),
      }
    }
    const upTo = debouncedParsed
      .slice(0, index + 1)
      .filter((entry) => entry.stage.enabled)
    if (upTo.some((entry) => entry.error)) {
      return {
        pipeline: null,
        blocked: t(
          'Fix the errors in this stage or the stages above to see a preview.',
        ),
      }
    }
    return {
      pipeline: upTo.map((entry) => entry.value as EJson),
      blocked: null,
    }
  }

  const textPreview = useMemo(() => {
    try {
      return {
        pipeline: previewablePipeline(parseShellArray(debouncedText)),
        blocked: null,
      }
    } catch {
      return {
        pipeline: null,
        blocked: t('Fix the pipeline to see a preview.'),
      }
    }
  }, [debouncedText, t])

  return (
    <TooltipProvider delayDuration={0}>
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="flex flex-wrap items-center gap-2 border-b border-border px-4 py-3 sm:px-6">
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            value={mode}
            onValueChange={(next) => {
              if (next === 'text' && mode !== 'text') toText()
              if (next === 'stages' && mode !== 'stages') toStages()
            }}
            aria-label={t('Pipeline editor')}
          >
            <ToggleGroupItem value="stages" className="h-8 px-3 text-[13px]">
              {t('Stages')}
            </ToggleGroupItem>
            <ToggleGroupItem value="text" className="h-8 px-3 text-[13px]">
              {t('Text')}
            </ToggleGroupItem>
          </ToggleGroup>
          {mode === 'stages' ? (
            <Button
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 text-[13px]"
              onClick={() => insertStage(stages.length)}
            >
              <Plus className="h-3.5 w-3.5" />
              {t('Add stage')}
            </Button>
          ) : null}
          <div className="ms-1 flex items-center gap-2">
            <Switch
              id="mongo-agg-preview"
              checked={autoPreview}
              onCheckedChange={setAutoPreview}
            />
            <label htmlFor="mongo-agg-preview" className="text-[13px]">
              {t('Preview')}
            </label>
            <Select
              value={String(limit)}
              onValueChange={(value) => setLimit(Number(value))}
              disabled={!autoPreview}
            >
              <SelectTrigger
                className="h-8 w-40 text-[13px]"
                aria-label={t('Preview size')}
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {PREVIEW_LIMITS.map((item) => (
                  <SelectItem
                    key={item}
                    value={String(item)}
                    className="text-[13px]"
                  >
                    {t('{count} documents').replace(
                      '{count}',
                      item.toLocaleString(getIntlLocale()),
                    )}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="ms-auto flex items-center gap-2">
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  variant="outline"
                  size="sm"
                  className="h-8 gap-1.5 text-[13px]"
                >
                  <MoreHorizontal className="h-3.5 w-3.5" />
                  {t('More')}
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem
                  disabled={!pipeline.value}
                  onSelect={() =>
                    pipeline.value &&
                    copyText(shellPipeline(collection, pipeline.value))
                  }
                >
                  <MenuItemContent icon={Copy}>
                    {t('Copy for mongosh')}
                  </MenuItemContent>
                </DropdownMenuItem>
                <DropdownMenuItem
                  disabled={!pipeline.value}
                  onSelect={() =>
                    pipeline.value &&
                    copyText(
                      JSON.stringify(
                        toRelaxed(toCanonical(pipeline.value)),
                        null,
                        2,
                      ),
                    )
                  }
                >
                  <MenuItemContent icon={FileJson}>
                    {t('Copy as Extended JSON')}
                  </MenuItemContent>
                </DropdownMenuItem>
                <DropdownMenuItem
                  disabled={Boolean(viewReason)}
                  onSelect={() => setViewOpen(true)}
                >
                  <MenuItemContent icon={Layers}>
                    {t('Save as view')}
                  </MenuItemContent>
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={clearPipeline}>
                  <MenuItemContent icon={Eraser}>
                    {t('Clear pipeline')}
                  </MenuItemContent>
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex">
                  <Button
                    variant="outline"
                    size="sm"
                    className="h-8 text-[13px]"
                    disabled={Boolean(runError)}
                    onClick={() => setExplainOpen(true)}
                  >
                    {t('Explain')}
                  </Button>
                </span>
              </TooltipTrigger>
              {runError ? (
                <TooltipContent side="bottom" className="max-w-xs text-xs">
                  {runError}
                </TooltipContent>
              ) : null}
            </Tooltip>
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex">
                  <Button
                    size="sm"
                    className="h-8 gap-1.5 text-[13px]"
                    disabled={Boolean(runError) || running}
                    onClick={requestRun}
                  >
                    {running ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Play className="h-3.5 w-3.5" />
                    )}
                    {t('Run')}
                  </Button>
                </span>
              </TooltipTrigger>
              <TooltipContent side="bottom" className="max-w-xs text-xs">
                {runError ??
                  t('Run the whole pipeline ({shortcut} in an editor)').replace(
                    '{shortcut}',
                    isMac ? '⌘↵' : 'Ctrl+↵',
                  )}
              </TooltipContent>
            </Tooltip>
          </div>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto px-4 py-4 sm:px-6">
          {mode === 'text' ? (
            <div className="space-y-4">
              <div className="overflow-hidden rounded-xl border border-border bg-card/50">
                <div className="px-4 py-3 text-[13px] font-medium">
                  {t('Pipeline')}
                </div>
                <div className="border-t border-border px-4 py-3">
                  <MongoCodeEditor
                    value={text}
                    onChange={setText}
                    validate={(value) => {
                      parseShellArray(value)
                    }}
                    fields={fields}
                    collections={collectionNames}
                    height={360}
                    ariaLabel={t('Pipeline')}
                    onSubmit={requestRun}
                  />
                </div>
                <div className="border-t border-border bg-muted/20 px-4 py-3">
                  <StagePreview
                    projectId={projectId}
                    databaseId={databaseId}
                    collection={collection}
                    pipeline={textPreview.pipeline}
                    limit={limit}
                    blockedReason={
                      autoPreview ? textPreview.blocked : t('Previews are off.')
                    }
                    label={t('Output')}
                  />
                </div>
              </div>
            </div>
          ) : stages.length === 0 ? (
            <div className="mx-auto flex max-w-xl flex-col items-center px-6 py-16 text-center">
              <p className="text-[15px] font-medium">
                {t('Build an aggregation pipeline')}
              </p>
              <p className="mt-2 text-[13px] text-muted-foreground">
                {t(
                  'Transform, group and join documents one stage at a time. Each stage shows a preview of its output, so you can see the result before you run it.',
                )}
              </p>
              <div className="mt-5 flex flex-wrap justify-center gap-2">
                {QUICK_STAGES.map((operator) => (
                  <Button
                    key={operator}
                    variant="outline"
                    size="sm"
                    className="h-8 font-mono text-[12px]"
                    onClick={() => insertStage(0, operator)}
                  >
                    {operator}
                  </Button>
                ))}
              </div>
            </div>
          ) : (
            <div className="space-y-3">
              {parsed.map((item, index) => {
                const { stage, error } = item
                const preview = previewFor(index)
                return (
                  <div key={stage.id}>
                    <div
                      className={cn(
                        'overflow-hidden rounded-xl border bg-card/50',
                        error ? 'border-destructive/40' : 'border-border',
                      )}
                    >
                      <div className="flex flex-wrap items-center gap-2 border-b border-border px-3 py-2">
                        <span className="w-14 text-[12px] font-medium text-muted-foreground tabular-nums">
                          {t('Stage {number}').replace(
                            '{number}',
                            String(index + 1),
                          )}
                        </span>
                        <Select
                          value={stage.operator}
                          onValueChange={(operator) =>
                            changeOperator(stage, operator)
                          }
                        >
                          <SelectTrigger
                            className="h-8 w-44 font-mono text-[12px]"
                            aria-label={t('Stage operator')}
                          >
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent className="max-h-80">
                            {MONGO_STAGE_OPERATORS.map((operator) => (
                              <SelectItem
                                key={operator}
                                value={operator}
                                className="font-mono text-[12px]"
                              >
                                {operator}
                              </SelectItem>
                            ))}
                          </SelectContent>
                        </Select>
                        <Switch
                          checked={stage.enabled}
                          onCheckedChange={(enabled) =>
                            updateStage(stage.id, { enabled })
                          }
                          aria-label={t('Stage on')}
                        />
                        {isWriteOperator(stage.operator) ? (
                          <Badge variant="warning" className="text-[10px]">
                            {t('Writes data')}
                          </Badge>
                        ) : null}
                        <div className="ms-auto flex items-center">
                          <IconButton
                            label={t('Move up')}
                            disabled={index === 0}
                            onClick={() => moveStage(index, -1)}
                          >
                            <ArrowUp className="h-3.5 w-3.5" />
                          </IconButton>
                          <IconButton
                            label={t('Move down')}
                            disabled={index === stages.length - 1}
                            onClick={() => moveStage(index, 1)}
                          >
                            <ArrowDown className="h-3.5 w-3.5" />
                          </IconButton>
                          <IconButton
                            label={t('Duplicate')}
                            onClick={() =>
                              setStages((current) => [
                                ...current.slice(0, index + 1),
                                newStage(stage.operator, stage.text),
                                ...current.slice(index + 1),
                              ])
                            }
                          >
                            <CopyPlus className="h-3.5 w-3.5" />
                          </IconButton>
                          <IconButton
                            label={t('Delete stage')}
                            onClick={() =>
                              setStages((current) =>
                                current.filter(
                                  (entry) => entry.id !== stage.id,
                                ),
                              )
                            }
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </IconButton>
                        </div>
                      </div>
                      <div
                        className={cn(
                          'grid gap-0 xl:grid-cols-[minmax(0,26rem)_minmax(0,1fr)]',
                          !stage.enabled && 'opacity-60',
                        )}
                      >
                        <div className="min-w-0 border-b border-border p-3 xl:border-e xl:border-b-0">
                          <MongoCodeEditor
                            value={stage.text}
                            onChange={(value) =>
                              updateStage(stage.id, { text: value })
                            }
                            validate={(value) => {
                              parseShell(value)
                            }}
                            fields={fields}
                            collections={collectionNames}
                            height={180}
                            ariaLabel={t('Stage {number}').replace(
                              '{number}',
                              String(index + 1),
                            )}
                            onSubmit={requestRun}
                          />
                          {error ? (
                            <p className="mt-2 text-[12px] break-words text-destructive">
                              {error}
                            </p>
                          ) : null}
                        </div>
                        <div className="min-w-0 bg-muted/20 p-3">
                          <StagePreview
                            projectId={projectId}
                            databaseId={databaseId}
                            collection={collection}
                            pipeline={preview.pipeline}
                            limit={limit}
                            blockedReason={preview.blocked}
                            label={t('Output after {stage}').replace(
                              '{stage}',
                              stage.operator,
                            )}
                          />
                        </div>
                      </div>
                    </div>
                    <div className="flex justify-center py-1">
                      <DropdownMenu>
                        <DropdownMenuTrigger asChild>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="h-7 gap-1 text-[12px] text-muted-foreground"
                          >
                            <Plus className="h-3 w-3" />
                            {t('Add stage')}
                            <ChevronDown className="h-3 w-3" />
                          </Button>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent
                          align="center"
                          className="max-h-80 overflow-y-auto"
                        >
                          {MONGO_STAGE_OPERATORS.map((operator) => (
                            <DropdownMenuItem
                              key={operator}
                              className="font-mono text-[12px]"
                              onSelect={() => insertStage(index + 1, operator)}
                            >
                              {operator}
                            </DropdownMenuItem>
                          ))}
                        </DropdownMenuContent>
                      </DropdownMenu>
                    </div>
                  </div>
                )
              })}
            </div>
          )}

          {results ? (
            <div className="mt-4 overflow-hidden rounded-xl border border-border bg-card/50">
              <div className="flex items-center gap-2 border-b border-border px-4 py-3">
                <p className="text-[13px] font-medium">{t('Results')}</p>
                <p className="text-[12px] text-muted-foreground tabular-nums">
                  {results.documents.length === 1
                    ? t('1 document')
                    : results.documents.length >= RUN_BATCH_SIZE
                      ? t('First {count} documents').replace(
                          '{count}',
                          RUN_BATCH_SIZE.toLocaleString(getIntlLocale()),
                        )
                      : t('{count} documents').replace(
                          '{count}',
                          results.documents.length.toLocaleString(getIntlLocale()),
                        )}{' '}
                  · {results.durationMs.toLocaleString(getIntlLocale())} ms
                </p>
                <Button
                  variant="ghost"
                  size="icon"
                  className="ms-auto h-7 w-7"
                  aria-label={t('Close results')}
                  onClick={() => setResults(null)}
                >
                  <X className="h-3.5 w-3.5" />
                </Button>
              </div>
              <div className="max-h-[32rem] space-y-2 overflow-y-auto px-4 py-3">
                {results.documents.length === 0 ? (
                  <p className="py-6 text-center text-[13px] text-muted-foreground">
                    {results.writes
                      ? t(
                          'The pipeline wrote its output and returned no documents.',
                        )
                      : t('The pipeline returned no documents.')}
                  </p>
                ) : (
                  results.documents.map((document, index) => (
                    <DocumentCard key={index} document={document} />
                  ))
                )}
              </div>
            </div>
          ) : null}
        </div>
      </div>

      <MongoExplainDialog
        open={explainOpen}
        onOpenChange={setExplainOpen}
        projectId={projectId}
        databaseId={databaseId}
        command={explainCommandValue}
      />

      <MongoCreateCollectionDialog
        open={viewOpen}
        onOpenChange={setViewOpen}
        projectId={projectId}
        databaseId={databaseId}
        initialView={viewInitial}
        onCreated={(name) =>
          void navigate(
            mongoNav({ projectId, databaseId })
              .collection({ collectionId: name })
              .documents(),
          )
        }
      />

      <ConfirmActionDialog
        open={confirmWrite}
        onOpenChange={setConfirmWrite}
        title={t('Run a pipeline that writes data')}
        description={
          <>
            {t(
              'This pipeline ends with {operator} and writes its results to {name}.',
            )
              .replace('{operator}', writeStage?.operator ?? '')
              .replace('{name}', writeStage?.name ?? '')}{' '}
            {writeStage?.operator === '$out'
              ? t('$out replaces every document in that collection.')
              : t('$merge inserts and updates documents in that collection.')}
          </>
        }
        confirmLabel={t('Run')}
        onConfirm={() => {
          setConfirmWrite(false)
          void run()
        }}
        isConfirming={running}
      />
    </TooltipProvider>
  )
}
