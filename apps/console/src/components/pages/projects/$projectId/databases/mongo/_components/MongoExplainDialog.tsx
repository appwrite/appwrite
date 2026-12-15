import { useEffect, useState } from 'react'
import { AlertTriangle, RefreshCw } from 'lucide-react'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useExplainMongoCommand } from '@/lib/react-query/hooks'
import type { MongoCommand, MongoExplainVerbosity } from '@/lib/mongo/commands'
import type { MongoExplainSummary, MongoPlanStage } from '@/lib/mongo/explain'
import { toRelaxed } from '@/lib/mongo/ejson'

const VERBOSITIES: { value: MongoExplainVerbosity; label: string }[] = [
  { value: 'executionStats', label: 'Execution stats' },
  { value: 'allPlansExecution', label: 'All plans' },
  { value: 'queryPlanner', label: 'Query planner only' },
]

function formatCount(value: number | null): string {
  return value === null ? '-' : value.toLocaleString()
}

function Metric({
  label,
  value,
  hint,
}: {
  label: string
  value: string
  hint?: string
}) {
  return (
    <div className="rounded-lg border border-border bg-card/50 px-4 py-3">
      <p className="text-[11px] font-medium tracking-wide text-muted-foreground uppercase">
        {label}
      </p>
      <p className="mt-1 text-[18px] font-semibold tabular-nums">{value}</p>
      {hint ? (
        <p className="mt-0.5 text-[11px] text-muted-foreground">{hint}</p>
      ) : null}
    </div>
  )
}

function StageCard({ stage, depth }: { stage: MongoPlanStage; depth: number }) {
  const t = useT()
  const scan = stage.stage === 'COLLSCAN'
  const sort = stage.stage === 'SORT'
  return (
    <div className={cn(depth > 0 && 'ms-5 border-s border-border ps-4')}>
      <div
        className={cn(
          'rounded-lg border bg-card/50 px-3 py-2.5',
          scan || sort ? 'border-amber-500/40' : 'border-border',
        )}
      >
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-mono text-[13px] font-semibold">
            {stage.stage}
          </span>
          {stage.indexName ? (
            <Badge variant="info" className="font-mono text-[10px]">
              {stage.indexName}
            </Badge>
          ) : null}
          {stage.keyPattern ? (
            <span className="font-mono text-[11px] text-muted-foreground">
              {stage.keyPattern}
            </span>
          ) : null}
          {stage.direction ? (
            <span className="text-[11px] text-muted-foreground">
              {stage.direction}
            </span>
          ) : null}
        </div>
        <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-[12px] text-muted-foreground tabular-nums">
          {stage.nReturned !== null ? (
            <span>
              {t('Returned')}{' '}
              <span className="text-foreground">
                {formatCount(stage.nReturned)}
              </span>
            </span>
          ) : null}
          {stage.keysExamined !== null ? (
            <span>
              {t('Keys examined')}{' '}
              <span className="text-foreground">
                {formatCount(stage.keysExamined)}
              </span>
            </span>
          ) : null}
          {stage.docsExamined !== null ? (
            <span>
              {t('Documents examined')}{' '}
              <span className="text-foreground">
                {formatCount(stage.docsExamined)}
              </span>
            </span>
          ) : null}
          {stage.executionTimeMillisEstimate !== null ? (
            <span>
              {t('Time')}{' '}
              <span className="text-foreground">
                {stage.executionTimeMillisEstimate} ms
              </span>
            </span>
          ) : null}
        </div>
        {stage.filter ? (
          <p className="mt-1.5 font-mono text-[11px] break-all text-muted-foreground">
            {stage.filter}
          </p>
        ) : null}
      </div>
      {stage.children.length > 0 ? (
        <div className="mt-2 space-y-2">
          {stage.children.map((child, index) => (
            <StageCard key={index} stage={child} depth={depth + 1} />
          ))}
        </div>
      ) : null}
    </div>
  )
}

export function MongoExplainSummaryView({
  summary,
  executed,
}: {
  summary: MongoExplainSummary
  executed: boolean
}) {
  const t = useT()
  return (
    <div className="space-y-4">
      {summary.collectionScan ? (
        <div className="flex items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/5 px-3 py-2">
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
          <p className="text-[12px] leading-relaxed">
            {summary.totalDocsExamined === null
              ? t(
                  'This query scans the collection without an index. An index on the filtered fields lets MongoDB read only the matching documents.',
                )
              : summary.totalDocsExamined === 1
                ? t(
                    'Scanned 1 document without an index. An index on the filtered fields lets MongoDB read only the matching documents.',
                  )
                : t(
                    'Scanned {count} documents without an index. An index on the filtered fields lets MongoDB read only the matching documents.',
                  ).replace('{count}', formatCount(summary.totalDocsExamined))}
          </p>
        </div>
      ) : null}
      {summary.inMemorySort ? (
        <div className="flex items-start gap-2 rounded-md border border-amber-500/30 bg-amber-500/5 px-3 py-2">
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-600 dark:text-amber-400" />
          <p className="text-[12px] leading-relaxed">
            {t(
              'Results are sorted in memory. An index whose keys match the sort returns them already in order.',
            )}
          </p>
        </div>
      ) : null}

      {executed ? (
        <div className="grid gap-3 sm:grid-cols-4">
          <Metric
            label={t('Returned')}
            value={formatCount(summary.nReturned)}
          />
          <Metric
            label={t('Keys examined')}
            value={formatCount(summary.totalKeysExamined)}
          />
          <Metric
            label={t('Documents examined')}
            value={formatCount(summary.totalDocsExamined)}
            hint={
              summary.efficiency !== null && summary.efficiency > 1
                ? `${summary.efficiency.toLocaleString(undefined, { maximumFractionDigits: 1 })} ${t('per document returned')}`
                : undefined
            }
          />
          <Metric
            label={t('Execution time')}
            value={
              summary.executionTimeMillis === null
                ? '-'
                : `${summary.executionTimeMillis} ms`
            }
          />
        </div>
      ) : null}

      <div className="flex flex-wrap items-center gap-2 text-[12px]">
        <span className="text-muted-foreground">{t('Index used')}</span>
        {summary.indexes.length > 0 ? (
          summary.indexes.map((name) => (
            <Badge
              key={name}
              variant="success"
              className="font-mono text-[10px]"
            >
              {name}
            </Badge>
          ))
        ) : (
          <Badge variant="warning" className="text-[10px]">
            {t('None')}
          </Badge>
        )}
        {summary.rejectedPlans > 0 ? (
          <span className="text-muted-foreground">
            · {summary.rejectedPlans}{' '}
            {summary.rejectedPlans === 1
              ? t('plan rejected')
              : t('plans rejected')}
          </span>
        ) : null}
        {summary.engine ? (
          <span className="text-muted-foreground">
            ·{' '}
            {summary.engine === 'sbe'
              ? t('Slot-based engine')
              : t('Classic engine')}
          </span>
        ) : null}
      </div>

      {summary.stages ? (
        <div className="space-y-2">
          <p className="text-[12px] font-medium">{t('Winning plan')}</p>
          <StageCard stage={summary.stages} depth={0} />
        </div>
      ) : null}

      {summary.pipelineStages.length > 0 ? (
        <div className="space-y-2">
          <p className="text-[12px] font-medium">{t('Pipeline stages')}</p>
          <div className="space-y-1.5">
            {summary.pipelineStages.map((stage, index) => (
              <div
                key={`${stage.name}-${index}`}
                className="flex items-center justify-between gap-3 rounded-lg border border-border bg-card/50 px-3 py-2 text-[12px]"
              >
                <span className="font-mono font-semibold">{stage.name}</span>
                <span className="text-muted-foreground tabular-nums">
                  {stage.nReturned !== null
                    ? `${t('Returned')} ${stage.nReturned.toLocaleString()}`
                    : null}
                  {stage.executionTimeMillisEstimate !== null
                    ? ` · ${stage.executionTimeMillisEstimate} ms`
                    : null}
                </span>
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </div>
  )
}

export function MongoExplainDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
  command,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  command: MongoCommand | null
}) {
  const t = useT()
  const [verbosity, setVerbosity] =
    useState<MongoExplainVerbosity>('executionStats')
  const [view, setView] = useState<'visual' | 'raw'>('visual')
  const explain = useExplainMongoCommand(projectId, databaseId)
  const { mutate, reset } = explain

  useEffect(() => {
    if (!open || !command) return
    mutate({ command, verbosity })
  }, [command, mutate, open, verbosity])

  useEffect(() => {
    if (open) return
    reset()
    setView('visual')
  }, [open, reset])

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[min(90dvh,860px)] flex-col gap-0 overflow-hidden p-0 sm:max-w-3xl">
        <DialogHeader className="shrink-0 px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Explain plan')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              'How MongoDB runs the query: the plan it chose, the indexes it used and how much it read.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="flex shrink-0 items-center justify-between gap-3 border-y border-border px-6">
          <div className="flex" role="tablist">
            {(['visual', 'raw'] as const).map((item) => (
              <button
                key={item}
                type="button"
                role="tab"
                aria-selected={view === item}
                onClick={() => setView(item)}
                className={cn(
                  'relative cursor-pointer px-3 py-2.5 text-[13px] font-medium transition-colors',
                  view === item
                    ? 'text-foreground'
                    : 'text-muted-foreground hover:text-foreground/80',
                )}
              >
                {item === 'visual' ? t('Visual') : t('Raw output')}
                {view === item ? (
                  <div className="absolute start-0 end-0 bottom-0 h-[2px] bg-foreground" />
                ) : null}
              </button>
            ))}
          </div>
          <Select
            value={verbosity}
            onValueChange={(value) =>
              setVerbosity(value as MongoExplainVerbosity)
            }
          >
            <SelectTrigger className="h-8 w-44 text-[12px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {VERBOSITIES.map((item) => (
                <SelectItem
                  key={item.value}
                  value={item.value}
                  className="text-[12px]"
                >
                  {t(item.label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="min-h-[320px] flex-1 overflow-y-auto px-6 py-4">
          {explain.error ? (
            <div className="space-y-3">
              <p className="rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2 text-[12px] text-destructive">
                {getErrorMessage(explain.error)}
              </p>
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-8 gap-1.5 text-[13px]"
                onClick={() => command && mutate({ command, verbosity })}
              >
                <RefreshCw className="h-3.5 w-3.5" />
                {t('Retry')}
              </Button>
            </div>
          ) : explain.data ? (
            view === 'visual' ? (
              <MongoExplainSummaryView
                summary={explain.data.summary}
                executed={verbosity !== 'queryPlanner'}
              />
            ) : (
              <CodeBlock
                code={JSON.stringify(toRelaxed(explain.data.raw), null, 2)}
                language="json"
                copyInside
              />
            )
          ) : (
            <p className="py-10 text-center text-[13px] text-muted-foreground">
              {t('Running explain…')}
            </p>
          )}
        </div>
        <div className="flex shrink-0 flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button type="button" onClick={() => onOpenChange(false)}>
            {t('Done')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}
