import { useEffect, useMemo, useRef, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { ChevronRight, Copy, Eraser, Loader2, Play } from 'lucide-react'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Button } from '@/components/ui/button'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { cn } from '@/lib/utils'
import { copyToClipboard } from '@/lib/utils/context-menu'
import {
  bsonType,
  formatShell,
  isEJsonObject,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { summarizeExplain } from '@/lib/mongo/explain'
import { mongoNav } from '@/lib/mongo-database-routes'
import type { MongoShellOutput as Output } from '@/lib/mongo/shell'
import { useT } from '@/lib/i18n/translate'
import { MongoExplainSummaryView } from './MongoExplainDialog'
import { MongoDocumentTree, MongoScalar, MongoValueView } from './MongoValue'
import type { MongoShellBlock } from './MongoShellContext'

type ViewMode = 'tree' | 'json'

/** Text to copy for a result: documents and values in shell syntax. */
function outputText(output: Output): string {
  switch (output.type) {
    case 'documents':
      return formatShell(output.documents, 2)
    case 'value':
      return typeof output.value === 'string'
        ? output.value
        : formatShell(output.value, 2)
    case 'explain':
      return formatShell(output.explain, 2)
    case 'names':
      return output.names.join('\n')
    case 'text':
      return output.text
  }
}

function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString(getIntlLocale())} ${count === 1 ? one : many}`
}

function formatDuration(ms: number | undefined): string | null {
  if (ms === undefined) return null
  return ms < 1000
    ? `${Math.max(0, Math.round(ms))} ms`
    : `${(ms / 1000).toFixed(2)} s`
}

function JsonBlock({ value }: { value: EJson }) {
  return (
    <pre className="overflow-x-auto whitespace-pre font-mono text-[12px] leading-5 text-foreground">
      {formatShell(value, 2)}
    </pre>
  )
}

function DocumentsOutput({
  documents,
  view,
}: {
  documents: EJsonObject[]
  view: ViewMode
}) {
  const t = useT()
  if (documents.length === 0) {
    return (
      <p className="text-[12px] text-muted-foreground">{t('No documents.')}</p>
    )
  }
  return (
    <div className="space-y-1.5">
      {documents.map((document, index) => (
        <div
          key={index}
          className="rounded-md border border-border bg-background px-3 py-2"
        >
          {view === 'json' ? (
            <JsonBlock value={document} />
          ) : (
            <MongoDocumentTree document={document} />
          )}
        </div>
      ))}
    </div>
  )
}

function ValueOutput({ value, view }: { value: EJson; view: ViewMode }) {
  const nested = Array.isArray(value) || bsonType(value) === 'object'
  if (!nested) {
    return (
      <div className="font-mono text-[13px]">
        <MongoScalar value={value} />
      </div>
    )
  }
  if (Array.isArray(value) && value.length === 0) {
    return <p className="font-mono text-[12px] text-muted-foreground">[]</p>
  }
  if (isEJsonObject(value) && Object.keys(value).length === 0) {
    return <p className="font-mono text-[12px] text-muted-foreground">{'{}'}</p>
  }
  return (
    <div className="rounded-md border border-border bg-background px-3 py-2">
      {view === 'json' ? (
        <JsonBlock value={value} />
      ) : (
        <MongoValueView value={value} expandDepth={2} />
      )}
    </div>
  )
}

function ExplainOutput({ explain }: { explain: EJsonObject }) {
  const t = useT()
  const summary = useMemo(() => summarizeExplain(explain), [explain])
  const executed = isEJsonObject(explain.executionStats)
  return (
    <div className="space-y-3 rounded-md border border-border bg-background px-4 py-3">
      <MongoExplainSummaryView summary={summary} executed={executed} />
      <details className="group">
        <summary className="flex cursor-pointer list-none items-center gap-1 text-[12px] text-muted-foreground hover:text-foreground">
          {/* Points to the inline end when closed and down when open, in
              either direction: the open rotation outranks the RTL turn. */}
          <ChevronRight className="icon-no-rtl-flip h-3.5 w-3.5 transition-transform rtl:rotate-180 group-open:rotate-90" />
          {t('Full explain output')}
        </summary>
        <div className="mt-2 max-h-96 overflow-auto rounded-md bg-muted/30 px-3 py-2">
          <JsonBlock value={explain} />
        </div>
      </details>
    </div>
  )
}

function NamesOutput({
  names,
  projectId,
  databaseId,
}: {
  names: string[]
  projectId: string
  databaseId: string
}) {
  const t = useT()
  if (names.length === 0) {
    return (
      <p className="text-[12px] text-muted-foreground">
        {t('No collections yet.')}
      </p>
    )
  }
  return (
    <div className="flex flex-wrap gap-1.5">
      {names.map((name) => (
        <Link
          key={name}
          {...mongoNav({ projectId, databaseId })
            .collection({ collectionId: name })
            .documents()}
          className="rounded-md border border-border bg-background px-2 py-1 font-mono text-[12px] text-foreground transition-colors hover:bg-muted/60"
        >
          {name}
        </Link>
      ))}
    </div>
  )
}

function BlockSummary({ block }: { block: MongoShellBlock }) {
  const t = useT()
  const output = block.output
  let label: string | null = null
  if (block.error) label = t('Error')
  else if (output?.type === 'documents')
    label = plural(output.documents.length, t('document'), t('documents'))
  else if (output?.type === 'names')
    label = plural(output.names.length, t('collection'), t('collections'))
  else if (output?.type === 'explain') label = t('Query plan')
  const duration = formatDuration(block.durationMs)
  const parts = [label, duration].filter(Boolean)
  if (parts.length === 0) return null
  return (
    <span
      className={cn(
        'shrink-0 text-[11px] tabular-nums',
        block.error ? 'text-destructive' : 'text-muted-foreground',
      )}
    >
      {parts.join(' · ')}
    </span>
  )
}

function ShellBlock({
  block,
  view,
  isLast,
  canShowMore,
  isRunning,
  onShowMore,
  onJump,
  projectId,
  databaseId,
}: {
  block: MongoShellBlock
  view: ViewMode
  isLast: boolean
  canShowMore: boolean
  isRunning: boolean
  onShowMore: () => void
  onJump: (offset: number) => void
  projectId: string
  databaseId: string
}) {
  const t = useT()
  const output = block.output
  const [typeItBefore, typeItAfter = ''] =
    t('or type {command}').split('{command}')
  return (
    <div
      data-shell-block={block.id}
      className="group/block border-b border-border/70 px-4 py-3 sm:px-6"
    >
      <div className="flex items-start justify-between gap-3">
        <button
          type="button"
          onClick={() => onJump(block.offset)}
          className="flex min-w-0 items-start gap-1.5 text-start font-mono text-[12px] leading-5 text-muted-foreground transition-colors hover:text-foreground"
          title={t('Show in the editor')}
        >
          <span aria-hidden className="select-none text-muted-foreground/60">
            &gt;
          </span>
          <span
            dir="ltr"
            className="line-clamp-3 whitespace-pre-wrap break-all"
          >
            {block.statement}
          </span>
        </button>
        <div className="flex shrink-0 items-center gap-2">
          <BlockSummary block={block} />
          {output ? (
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="h-6 w-6 text-muted-foreground opacity-0 transition-opacity group-hover/block:opacity-100 focus-visible:opacity-100"
                  onClick={() =>
                    void copyToClipboard(t('Result'), outputText(output))
                  }
                  aria-label={t('Copy result')}
                >
                  <Copy className="h-3 w-3" />
                </Button>
              </TooltipTrigger>
              <TooltipContent side="top">{t('Copy result')}</TooltipContent>
            </Tooltip>
          ) : null}
        </div>
      </div>
      <div className="mt-2 min-w-0">
        {block.error ? (
          <pre className="whitespace-pre-wrap break-words rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2 font-mono text-[12px] leading-5 text-destructive">
            {block.error}
          </pre>
        ) : output?.type === 'documents' ? (
          <DocumentsOutput documents={output.documents} view={view} />
        ) : output?.type === 'value' ? (
          <ValueOutput value={output.value} view={view} />
        ) : output?.type === 'explain' ? (
          <ExplainOutput explain={output.explain} />
        ) : output?.type === 'names' ? (
          <NamesOutput
            names={output.names}
            projectId={projectId}
            databaseId={databaseId}
          />
        ) : output?.type === 'text' ? (
          <pre className="whitespace-pre-wrap font-mono text-[12px] leading-5 text-foreground">
            {output.text}
          </pre>
        ) : null}
        {isLast && canShowMore ? (
          <div className="mt-2 flex items-center gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-7 text-[12px]"
              onClick={onShowMore}
              disabled={isRunning}
            >
              {t('Show more')}
            </Button>
            <span className="text-[11px] text-muted-foreground">
              {typeItBefore}
              <code className="font-mono">it</code>
              {typeItAfter}
            </span>
          </div>
        ) : null}
      </div>
    </div>
  )
}

/** The shell's results: one block per statement that ran, newest last. */
export function MongoShellOutput({
  blocks,
  hasMore,
  isRunning,
  onShowMore,
  onJump,
  onClear,
  onExample,
  examples,
  projectId,
  databaseId,
}: {
  blocks: MongoShellBlock[]
  /** The last result has another page. */
  hasMore: boolean
  isRunning: boolean
  onShowMore: () => void
  onJump: (offset: number) => void
  onClear: () => void
  /** Put an example statement in the editor. */
  onExample: (statement: string) => void
  examples: string[]
  projectId: string
  databaseId: string
}) {
  const t = useT()
  const [view, setView] = useState<ViewMode>('tree')
  const scrollRef = useRef<HTMLDivElement>(null)

  // The first result of the latest run stays at the top of the panel while
  // the run adds results below it, like a terminal that opens at the command.
  const latestRun = blocks.at(-1)?.run
  const firstOfRun =
    latestRun === undefined
      ? undefined
      : blocks.find((block) => block.run === latestRun)?.id
  const lastBlock = blocks.at(-1)?.id
  useEffect(() => {
    const container = scrollRef.current
    const first = container?.querySelector<HTMLElement>(
      `[data-shell-block="${firstOfRun}"]`,
    )
    if (!container || !first) return
    container.scrollTop +=
      first.getBoundingClientRect().top - container.getBoundingClientRect().top
  }, [firstOfRun, lastBlock])

  const totalMs = blocks.reduce(
    (sum, block) => sum + (block.durationMs ?? 0),
    0,
  )

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
      <div className="flex h-10 shrink-0 items-center justify-between gap-3 border-b border-border px-4 sm:px-6">
        <div className="flex min-w-0 items-center gap-2">
          <span className="text-[12px] font-medium text-foreground">
            {t('Output')}
          </span>
          {blocks.length > 0 ? (
            <span className="truncate text-[11px] tabular-nums text-muted-foreground">
              {plural(blocks.length, t('result'), t('results'))}
              {totalMs > 0 ? ` · ${formatDuration(totalMs)}` : ''}
            </span>
          ) : null}
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            value={view}
            onValueChange={(value) => {
              if (value === 'tree' || value === 'json') setView(value)
            }}
            aria-label={t('Result view')}
          >
            <ToggleGroupItem value="tree" className="h-7 px-2.5 text-[12px]">
              {t('Tree')}
            </ToggleGroupItem>
            <ToggleGroupItem value="json" className="h-7 px-2.5 text-[12px]">
              {t('JSON')}
            </ToggleGroupItem>
          </ToggleGroup>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="h-7 w-7 text-muted-foreground"
                onClick={onClear}
                disabled={blocks.length === 0}
                aria-label={t('Clear output')}
              >
                <Eraser className="h-3.5 w-3.5" />
              </Button>
            </TooltipTrigger>
            <TooltipContent side="bottom">{t('Clear output')}</TooltipContent>
          </Tooltip>
        </div>
      </div>
      <div ref={scrollRef} className="min-h-0 flex-1 overflow-y-auto">
        {blocks.length === 0 && !isRunning ? (
          <div className="flex w-full items-center justify-center px-4 py-8">
            <div className="w-full max-w-md">
              <EmptyState
                variant="centered"
                icon={Play}
                iconClassName="fill-current"
                iconSize="md"
                title={t('No results yet')}
                description={t(
                  'Write MongoDB shell commands in the editor above and run them. Results appear in this panel.',
                )}
                isEmpty
                className="w-full"
                action={
                  <div className="flex flex-wrap justify-center gap-1.5">
                    {examples.map((example) => (
                      <button
                        key={example}
                        type="button"
                        onClick={() => onExample(example)}
                        dir="ltr"
                        className="rounded-md border border-border bg-background px-2 py-1 font-mono text-[12px] text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground"
                      >
                        {example}
                      </button>
                    ))}
                  </div>
                }
              />
            </div>
          </div>
        ) : null}
        {blocks.map((block, index) => (
          <ShellBlock
            key={block.id}
            block={block}
            view={view}
            isLast={index === blocks.length - 1}
            canShowMore={hasMore}
            isRunning={isRunning}
            onShowMore={onShowMore}
            onJump={onJump}
            projectId={projectId}
            databaseId={databaseId}
          />
        ))}
        {isRunning ? (
          <div className="flex items-center gap-2 px-4 py-3 text-[12px] text-muted-foreground sm:px-6">
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
            {t('Running…')}
          </div>
        ) : null}
      </div>
    </div>
  )
}
