import { useCallback, useMemo, useState, type ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { AlertCircle, Gauge, Lightbulb, Loader2 } from 'lucide-react'
import { toast } from 'sonner'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { RefreshButton } from '@/components/global/shared/RefreshButton'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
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
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { localizeDigits } from '@/lib/i18n/currency'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { examinesTooMany, type MongoIndexSuggestion } from '@/lib/mongo/advisor'
import {
  isMongoExecutionCommand,
  MONGO_SQL_API_APP_NAME,
  profiledRead,
  withoutDriverFields,
  type MongoCommand,
  type MongoProfilerEntry,
  type MongoProfilerLevel,
} from '@/lib/mongo/commands'
import { formatShell, isEJsonObject } from '@/lib/mongo/ejson'
import { mongoNav } from '@/lib/mongo-database-routes'
import {
  mongoDatabaseName,
  useMongoAdvisor,
  useMongoCollections,
  useMongoDatabase,
  useMongoProfilerEntries,
  useMongoProfilerStatus,
  useUpdateMongoProfiler,
} from '@/lib/react-query/hooks'
import { useT, type Translator } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useDatabaseAdminOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { MongoExplainDialog } from './_components/MongoExplainDialog'
import { MongoIndexDrawer } from './_components/MongoIndexDrawer'
import { MysqlSegmentedToggle } from '../mysql/_components/MysqlSegmentedToggle'
import { DisabledReason } from './settings/_components/DisabledReason'
import { updateDisabledReason } from './settings/_components/mongo-database-settings-card'

/** Recorded operations the table shows, newest first. */
const ENTRY_LIMIT = 100

const ALL_COLLECTIONS = '__all__'

const MIN_MILLIS_OPTIONS = [0, 100, 500, 1000, 5000] as const

const LEVELS: { value: `${MongoProfilerLevel}`; label: string }[] = [
  { value: '0', label: 'Off' },
  { value: '1', label: 'Slow operations' },
  { value: '2', label: 'All operations' },
]

function formatMillis(ms: number): string {
  if (ms < 1000) return `${Math.round(ms).toLocaleString(getIntlLocale())} ms`
  if (ms < 60_000) return `${localizeDigits((ms / 1000).toFixed(ms < 10_000 ? 1 : 0))} s`
  return `${localizeDigits((ms / 60_000).toFixed(1))} min`
}

/** The command an entry ran, as a mongosh user would name it. */
function operationName(entry: MongoProfilerEntry): string {
  if (entry.op === 'command')
    return (entry.command && Object.keys(entry.command)[0]) || 'command'
  if (entry.op === 'query') return 'find'
  if (entry.op === 'remove') return 'delete'
  if (entry.op === 'getmore') return 'getMore'
  return entry.op || 'command'
}

function indexKeyText(key: MongoIndexSuggestion['key']): string {
  return formatShell(
    Object.fromEntries(key.map((part) => [part.field, part.value])),
    0,
  )
}

function SectionHeading({
  title,
  description,
}: {
  title: string
  description: string
}) {
  return (
    <div className="space-y-1">
      <h2 className="text-[14px] font-medium text-foreground">{title}</h2>
      <p className="max-w-3xl text-[13px] text-muted-foreground">
        {description}
      </p>
    </div>
  )
}

function WriteTooltip({
  tooltip,
  children,
}: {
  tooltip?: string
  children: ReactNode
}) {
  if (!tooltip) return <>{children}</>
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">{children}</span>
      </TooltipTrigger>
      <TooltipContent side="top" className="max-w-xs text-[12px]">
        {tooltip}
      </TooltipContent>
    </Tooltip>
  )
}

function PlanBadge({ plan, t }: { plan: string | null; t: Translator }) {
  if (!plan) return <span className="text-muted-foreground">-</span>
  if (plan.startsWith('COLLSCAN')) {
    return (
      <Badge
        variant="outline"
        className="border-amber-500/40 bg-amber-500/10 font-normal text-amber-700 dark:text-amber-400"
      >
        {t('Collection scan')}
      </Badge>
    )
  }
  return (
    <span
      dir="ltr"
      className="block max-w-[260px] truncate font-mono text-[12px] text-foreground"
      title={plan}
    >
      {plan}
    </span>
  )
}

// --------------------------------------------------------------- profiler --

type ProfilerDraft = {
  level: MongoProfilerLevel
  slowms: string
  samplePercent: string
}

/** Whether the API runs `profile`, which reads and sets the profiler. */
const PROFILER_AVAILABLE = isMongoExecutionCommand('profile')

/** In place of the settings where the API refuses `profile`. */
function ProfilerUnavailable() {
  const t = useT()
  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50 px-6 py-4">
      <h3 className="text-[15px] font-semibold text-foreground">
        {t('Profiler')}
      </h3>
      <p className="mt-1 max-w-3xl text-[13px] text-muted-foreground">
        {t(
          'The Console cannot read or change the profiler on this database, because it cannot run the profile command. To record slow operations, connect with mongosh and run db.setProfilingLevel(1, { slowms: 100 }). Operations it records appear below.',
        )}
      </p>
    </div>
  )
}

function ProfilerSettings({
  projectId,
  databaseId,
}: {
  projectId: string
  databaseId: string
}) {
  const t = useT()
  const status = useMongoProfilerStatus(projectId, databaseId)
  const update = useUpdateMongoProfiler(projectId, databaseId)
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess({
    isPending: update.isPending,
  })
  const [draft, setDraft] = useState<ProfilerDraft | null>(null)

  const current = status.data
  const saved: ProfilerDraft | null = current
    ? {
        level: current.level,
        slowms: String(current.slowms),
        samplePercent: String(Math.round(current.sampleRate * 100)),
      }
    : null
  const value = draft ?? saved
  const changed =
    !!draft &&
    !!saved &&
    (draft.level !== saved.level ||
      draft.slowms !== saved.slowms ||
      draft.samplePercent !== saved.samplePercent)

  const slowms = Number(value?.slowms)
  const percent = Number(value?.samplePercent)
  // Number('') is 0, so an empty field would otherwise save as 0.
  const invalid =
    !value?.slowms.trim() || !Number.isInteger(slowms) || slowms < 0
      ? t('The threshold must be a whole number of milliseconds.')
      : !value.samplePercent.trim() ||
          !Number.isFinite(percent) ||
          percent < 1 ||
          percent > 100
        ? t('The sample rate must be between 1% and 100%.')
        : null

  const save = async () => {
    if (!value || invalid) return
    try {
      await update.mutateAsync({
        level: value.level,
        slowms,
        sampleRate: percent / 100,
      })
      setDraft(null)
      toast.success(t('Profiler updated'))
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  const edit = (change: Partial<ProfilerDraft>) => {
    if (value) setDraft({ ...value, ...change })
  }

  // No access first, then what is wrong with the draft, then no changes.
  const updateReason = update.isPending
    ? undefined
    : (writeTooltip ??
      (changed
        ? (invalid ?? undefined)
        : updateDisabledReason(undefined, false, t)))

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="px-6 py-4">
        <div className="flex flex-wrap items-center gap-2">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Profiler')}
          </h3>
          {current ? (
            <Badge variant="outline" className="font-normal">
              {current.level === 0
                ? t('Off')
                : current.level === 1
                  ? t('Slower than {duration}').replace(
                      '{duration}',
                      `${current.slowms.toLocaleString(getIntlLocale())} ms`,
                    )
                  : t('All operations')}
            </Badge>
          ) : null}
        </div>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'The profiler records operations in system.profile, a 1 MB capped collection that keeps the newest entries. Slow operations and index suggestions below come from it.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      {status.error ? (
        <div className="px-6 py-4">
          <Alert variant="destructive">
            <AlertCircle className="h-4 w-4" />
            <AlertTitle>{t('Failed to read the profiler')}</AlertTitle>
            <AlertDescription className="text-[13px]">
              {getErrorMessage(status.error)}
            </AlertDescription>
          </Alert>
        </div>
      ) : (
        <>
          <div className="space-y-4 px-6 py-4">
            <div className="flex flex-col gap-4 lg:flex-row lg:items-end">
              <div className="space-y-2">
                <Label className="text-[13px]">{t('Record')}</Label>
                {/* A disabled fieldset disables the toggle's buttons too. */}
                <fieldset disabled={!value || !canWrite} className="min-w-0">
                  <MysqlSegmentedToggle
                    value={`${value?.level ?? 0}` as const}
                    onValueChange={(next) =>
                      edit({ level: Number(next) as MongoProfilerLevel })
                    }
                    options={LEVELS}
                    ariaLabel="Profiler level"
                  />
                </fieldset>
              </div>
              <div className="space-y-2">
                <Label htmlFor="mongo-profiler-slowms" className="text-[13px]">
                  {t('Slow operation threshold')}
                </Label>
                <div className="flex items-center gap-2">
                  <Input
                    id="mongo-profiler-slowms"
                    type="number"
                    min={0}
                    step={1}
                    value={value?.slowms ?? ''}
                    onChange={(event) => edit({ slowms: event.target.value })}
                    disabled={!value || !canWrite}
                    className="h-9 w-28 text-[13px]"
                  />
                  <span className="text-[13px] text-muted-foreground">ms</span>
                </div>
              </div>
              <div className="space-y-2">
                <Label htmlFor="mongo-profiler-sample" className="text-[13px]">
                  {t('Sample rate')}
                </Label>
                <div className="flex items-center gap-2">
                  <Input
                    id="mongo-profiler-sample"
                    type="number"
                    min={1}
                    max={100}
                    step={1}
                    value={value?.samplePercent ?? ''}
                    onChange={(event) =>
                      edit({ samplePercent: event.target.value })
                    }
                    disabled={!value || !canWrite}
                    className="h-9 w-24 text-[13px]"
                  />
                  <span className="text-[13px] text-muted-foreground">%</span>
                </div>
              </div>
            </div>
            <p className="text-[12px] text-muted-foreground">
              {t(
                'The threshold and sample rate apply to every database on the server, and to its slow query log.',
              )}{' '}
              {t('Settings last until the database restarts.')}
            </p>
            {value?.level === 2 ? (
              <p className="text-[12px] text-amber-700 dark:text-amber-400">
                {t(
                  'Recording every operation adds load to the database. Turn it back to slow operations when you are done.',
                )}
              </p>
            ) : null}
            {current?.filter ? (
              <p className="text-[12px] text-muted-foreground">
                {t(
                  'A profile filter is set on this database, so it decides which operations are recorded:',
                )}{' '}
                <code dir="ltr" className="font-mono text-foreground">
                  {formatShell(current.filter, 0)}
                </code>
              </p>
            ) : null}
          </div>
          <div className="border-t border-border bg-muted/30 px-6 py-4">
            <DisabledReason reason={updateReason}>
              <Button
                type="button"
                size="sm"
                className="h-9 text-[13px]"
                onClick={() => void save()}
                disabled={
                  !changed || !!invalid || !canWrite || update.isPending
                }
              >
                {t('Update')}
              </Button>
            </DisabledReason>
          </div>
        </>
      )}
    </div>
  )
}

// ---------------------------------------------------------------- advisor --

function SuggestionCard({
  suggestion,
  projectId,
  databaseId,
  canWrite,
  writeTooltip,
  onCreate,
}: {
  suggestion: MongoIndexSuggestion
  projectId: string
  databaseId: string
  canWrite: boolean
  writeTooltip?: string
  onCreate: (suggestion: MongoIndexSuggestion) => void
}) {
  const t = useT()
  const ratio = suggestion.docsExamined / Math.max(1, suggestion.returned)
  return (
    <div className="flex flex-col gap-3 rounded-xl border border-border bg-card/50 px-4 py-3 md:flex-row md:items-start md:justify-between">
      <div className="min-w-0 space-y-2">
        <div className="flex flex-wrap items-center gap-2">
          <Link
            {...mongoNav({ projectId, databaseId })
              .collection({ collectionId: suggestion.collection })
              .indexes()}
            className="text-[13px] font-medium text-foreground hover:underline"
          >
            {suggestion.collection}
          </Link>
          {suggestion.reason === 'collectionScan' ? (
            <Badge
              variant="outline"
              className="border-amber-500/40 bg-amber-500/10 font-normal text-amber-700 dark:text-amber-400"
            >
              {t('Collection scan')}
            </Badge>
          ) : (
            <Badge variant="outline" className="font-normal">
              {t('Reads {ratio} documents per result').replace(
                '{ratio}',
                Math.round(ratio).toLocaleString(getIntlLocale()),
              )}
            </Badge>
          )}
        </div>
        <code className="block break-all font-mono text-[13px] text-foreground">
          {indexKeyText(suggestion.key)}
        </code>
        {/* Each part is isolated, so a unit and the number after it do not
            read as one run in right-to-left languages. */}
        <p className="text-[12px] text-muted-foreground">
          {[
            (suggestion.occurrences === 1
              ? t('Seen once')
              : t('Seen {count} times')
            ).replace('{count}', suggestion.occurrences.toLocaleString(getIntlLocale())),
            `${t('Average')} ${formatMillis(suggestion.avgMillis)}`,
            `${t('Slowest')} ${formatMillis(suggestion.maxMillis)}`,
            t('{examined} documents read for {returned} returned')
              .replace('{examined}', suggestion.docsExamined.toLocaleString(getIntlLocale()))
              .replace('{returned}', suggestion.returned.toLocaleString(getIntlLocale())),
          ].map((part, index) => (
            <span key={part}>
              {index > 0 ? ' · ' : null}
              <bdi>{part}</bdi>
            </span>
          ))}
        </p>
        <p
          className="truncate text-[12px] text-muted-foreground"
          title={suggestion.sample}
        >
          {t('Filter')}:{' '}
          <code dir="ltr" className="font-mono">
            {suggestion.sample}
          </code>
        </p>
      </div>
      <WriteTooltip tooltip={writeTooltip}>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="h-8 shrink-0"
          onClick={() => onCreate(suggestion)}
          disabled={!canWrite}
        >
          {t('Create index')}
        </Button>
      </WriteTooltip>
    </div>
  )
}

function IndexSuggestions({
  projectId,
  databaseId,
  databaseName,
  profilerOff,
}: {
  projectId: string
  databaseId: string
  databaseName: string
  profilerOff: boolean
}) {
  const t = useT()
  const advisor = useMongoAdvisor(projectId, databaseId, databaseName)
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess()
  const [creating, setCreating] = useState<MongoIndexSuggestion | null>(null)
  const suggestions = advisor.data?.suggestions ?? []
  const analyzed = advisor.data?.analyzed ?? 0

  return (
    <section className="space-y-4">
      <SectionHeading
        title={t('Index suggestions')}
        description={t(
          'Indexes for recorded operations that scanned a whole collection or read far more documents than they returned. Fields matched exactly come first, then the sort, then ranges.',
        )}
      />
      {advisor.error ? (
        <Alert variant="destructive">
          <AlertCircle className="h-4 w-4" />
          <AlertTitle>{t('Failed to analyze operations')}</AlertTitle>
          <AlertDescription className="text-[13px]">
            {getErrorMessage(advisor.error)}
          </AlertDescription>
        </Alert>
      ) : advisor.isLoading ? (
        <div className="flex items-center gap-2 rounded-xl border border-border px-4 py-6 text-[13px] text-muted-foreground">
          <Loader2 className="h-4 w-4 animate-spin" />
          {t('Analyzing recorded operations...')}
        </div>
      ) : suggestions.length > 0 ? (
        <div className="space-y-3">
          {suggestions.map((suggestion) => (
            <SuggestionCard
              key={suggestion.id}
              suggestion={suggestion}
              projectId={projectId}
              databaseId={databaseId}
              canWrite={canWrite}
              writeTooltip={writeTooltip}
              onCreate={setCreating}
            />
          ))}
          <p className="text-[12px] text-muted-foreground">
            {t('Based on the last {count} recorded operations.').replace(
              '{count}',
              analyzed.toLocaleString(getIntlLocale()),
            )}
          </p>
        </div>
      ) : (
        <div className="rounded-xl border border-border px-4 py-8">
          <EmptyState
            variant="centered"
            icon={Lightbulb}
            iconSize="md"
            title={
              analyzed === 0 && profilerOff
                ? t('No operations recorded yet')
                : t('No index suggestions')
            }
            description={
              analyzed === 0
                ? profilerOff
                  ? t(
                      'Turn on the profiler for slow operations. Suggestions appear when one reads far more documents than it returns.',
                    )
                  : t(
                      'No slow operations recorded yet. Suggestions appear when one reads far more documents than it returns.',
                    )
                : t(
                    'The last {count} recorded operations use indexes well.',
                  ).replace('{count}', analyzed.toLocaleString(getIntlLocale()))
            }
            isEmpty
            className="w-full"
          />
        </div>
      )}
      {creating ? (
        <MongoIndexDrawer
          open
          onOpenChange={(open) => {
            if (!open) setCreating(null)
          }}
          projectId={projectId}
          databaseId={databaseId}
          collection={creating.collection}
          fields={creating.key.map((part) => part.field)}
          initialKeys={creating.key}
        />
      ) : null}
    </section>
  )
}

// ----------------------------------------------------------- operations --

function EntryDetails({
  entry,
  onOpenChange,
  onExplain,
}: {
  entry: MongoProfilerEntry | null
  onOpenChange: (open: boolean) => void
  onExplain: (command: MongoCommand) => void
}) {
  const t = useT()
  // A getMore continues a cursor; the command that opened it says what ran.
  const opener =
    entry?.op === 'getmore' && isEJsonObject(entry.raw.originatingCommand)
      ? entry.raw.originatingCommand
      : null
  const command = opener ?? entry?.command ?? null
  const written = command ? formatShell(withoutDriverFields(command), 2) : ''
  const read = profiledRead(command)
  const copyCommand = async () => {
    try {
      await navigator.clipboard.writeText(written)
      toast.success(t('Command copied'))
    } catch {
      toast.error(t('Failed to copy'))
    }
  }
  const facts = entry
    ? [
        [t('Duration'), formatMillis(entry.millis)],
        [t('Query plan'), entry.planSummary ?? '-'],
        [t('Documents examined'), entry.docsExamined?.toLocaleString(getIntlLocale()) ?? '-'],
        [t('Keys examined'), entry.keysExamined?.toLocaleString(getIntlLocale()) ?? '-'],
        [t('Returned'), entry.nreturned?.toLocaleString(getIntlLocale()) ?? '-'],
        [
          t('Application'),
          entry.appName === MONGO_SQL_API_APP_NAME
            ? t('Console')
            : (entry.appName ?? '-'),
        ],
      ]
    : []
  return (
    <Dialog open={!!entry} onOpenChange={onOpenChange}>
      <DialogContent className="p-0 sm:max-w-2xl">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>
            {entry
              ? t('{operation} on {collection}')
                  .replace('{operation}', operationName(entry))
                  .replace('{collection}', entry.collection || entry.ns)
              : ''}
          </DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {entry?.ts ? (
              <DateTooltip
                date={new Date(entry.ts).toISOString()}
                className="text-[13px]"
                showFormattedDate
              />
            ) : null}
          </DialogDescription>
        </DialogHeader>
        <div className="space-y-4 border-t border-border px-6 py-4">
          <dl className="grid grid-cols-2 gap-x-6 gap-y-3 sm:grid-cols-3">
            {facts.map(([label, text]) => (
              <div key={label} className="min-w-0">
                <dt className="text-[12px] text-muted-foreground">{label}</dt>
                <dd
                  className="truncate text-[13px] text-foreground"
                  title={text}
                >
                  {text}
                </dd>
              </div>
            ))}
          </dl>
          {command ? (
            <div className="space-y-2">
              <p className="text-[12px] text-muted-foreground">
                {opener ? t('Command that opened the cursor') : t('Command')}
              </p>
              <pre className="max-h-72 overflow-auto rounded-md border border-border bg-muted/30 p-3 font-mono text-[12px] leading-5 text-foreground">
                {written}
              </pre>
            </div>
          ) : null}
        </div>
        {command || read ? (
          <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
            {command ? (
              <Button
                type="button"
                variant="outline"
                onClick={() => void copyCommand()}
              >
                {t('Copy command')}
              </Button>
            ) : null}
            {read ? (
              <Button type="button" onClick={() => onExplain(read)}>
                {t('Explain')}
              </Button>
            ) : null}
          </div>
        ) : null}
      </DialogContent>
    </Dialog>
  )
}

type EntriesQuery = ReturnType<typeof useMongoProfilerEntries>

function SlowOperations({
  projectId,
  databaseId,
  profiler,
  entries,
  collection,
  onCollectionChange,
  minMillis,
  onMinMillisChange,
  onRefresh,
  isRefreshing,
}: {
  projectId: string
  databaseId: string
  profiler: { level: MongoProfilerLevel; slowms: number } | null
  entries: EntriesQuery
  collection: string
  onCollectionChange: (collection: string) => void
  minMillis: number
  onMinMillisChange: (ms: number) => void
  onRefresh: () => void
  isRefreshing: boolean
}) {
  const t = useT()
  const [selected, setSelected] = useState<MongoProfilerEntry | null>(null)
  const [explain, setExplain] = useState<MongoCommand | null>(null)
  const collections = useMongoCollections(projectId, databaseId)
  const update = useUpdateMongoProfiler(projectId, databaseId)
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess({
    isPending: update.isPending,
  })
  const rows = entries.data ?? []
  const names = useMemo(
    () =>
      (collections.data ?? [])
        .map((item) => item.name)
        .sort((a, b) => a.localeCompare(b)),
    [collections.data],
  )

  const turnOn = async () => {
    try {
      await update.mutateAsync({
        level: 1,
        slowms: profiler?.slowms ?? 100,
        sampleRate: 1,
      })
      toast.success(t('Profiler updated'))
    } catch (error) {
      toast.error(getErrorMessage(error))
    }
  }

  return (
    <section className="space-y-4">
      <div className="flex flex-col gap-3 md:flex-row md:items-end md:justify-between">
        <SectionHeading
          title={t('Slow operations')}
          description={t(
            'The newest operations the profiler recorded. Open one to see its command and plan.',
          )}
        />
        <div className="flex flex-wrap items-center gap-2">
          <Select value={collection} onValueChange={onCollectionChange}>
            <SelectTrigger
              className="h-8 w-48 text-[13px]"
              aria-label={t('Collection')}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={ALL_COLLECTIONS}>
                {t('All collections')}
              </SelectItem>
              {names.map((name) => (
                <SelectItem key={name} value={name}>
                  {name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Select
            value={String(minMillis)}
            onValueChange={(next) => onMinMillisChange(Number(next))}
          >
            <SelectTrigger
              className="h-8 w-40 text-[13px]"
              aria-label={t('Duration')}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {MIN_MILLIS_OPTIONS.map((ms) => (
                <SelectItem key={ms} value={String(ms)}>
                  {ms === 0
                    ? t('Any duration')
                    : t('Slower than {duration}').replace(
                        '{duration}',
                        formatMillis(ms),
                      )}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <RefreshButton
            onClick={onRefresh}
            isRefreshing={isRefreshing}
            className="h-8 w-8"
          />
        </div>
      </div>
      {entries.error ? (
        <Alert variant="destructive">
          <AlertCircle className="h-4 w-4" />
          <AlertTitle>{t('Failed to load recorded operations')}</AlertTitle>
          <AlertDescription className="text-[13px]">
            {getErrorMessage(entries.error)}
          </AlertDescription>
        </Alert>
      ) : rows.length === 0 && !entries.isLoading ? (
        <div className="rounded-xl border border-border px-4 py-8">
          <EmptyState
            variant="centered"
            icon={Gauge}
            iconSize="md"
            title={
              profiler?.level === 0
                ? t('The profiler is off')
                : t('No operations recorded')
            }
            description={
              profiler?.level === 0
                ? t(
                    'Turn it on to record operations slower than the threshold, then come back to see them here.',
                  )
                : collection !== ALL_COLLECTIONS || minMillis
                  ? t('No recorded operations match these filters.')
                  : !profiler
                    ? t(
                        'Operations the profiler records appear here. It records nothing until it is turned on.',
                      )
                    : profiler.level === 2
                      ? t('Recorded operations appear here.')
                      : t(
                          'Operations slower than {ms} ms appear here.',
                        ).replace('{ms}', String(profiler?.slowms ?? 100))
            }
            isEmpty
            className="w-full"
            action={
              profiler?.level === 0 ? (
                <WriteTooltip tooltip={writeTooltip}>
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => void turnOn()}
                    disabled={!canWrite || update.isPending}
                  >
                    {update.isPending ? (
                      <Loader2 className="me-1.5 h-3.5 w-3.5 animate-spin" />
                    ) : null}
                    {t('Record slow operations')}
                  </Button>
                </WriteTooltip>
              ) : undefined
            }
          />
        </div>
      ) : (
        <div className="overflow-hidden rounded-xl border border-border">
          <Table>
            <TableHeader>
              <TableRow className="hover:bg-transparent">
                <TableHead className="h-9 text-[12px]">{t('Time')}</TableHead>
                <TableHead className="h-9 text-[12px]">
                  {t('Operation')}
                </TableHead>
                <TableHead className="h-9 text-[12px]">
                  {t('Collection')}
                </TableHead>
                <TableHead className="h-9 text-end text-[12px]">
                  {t('Duration')}
                </TableHead>
                <TableHead className="h-9 text-[12px]">
                  {t('Query plan')}
                </TableHead>
                <TableHead className="h-9 text-end text-[12px]">
                  {t('Examined')}
                </TableHead>
                <TableHead className="h-9 text-end text-[12px]">
                  {t('Returned')}
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((entry, index) => {
                const wasteful = examinesTooMany(entry)
                return (
                  <TableRow
                    key={`${entry.ts ?? 0}-${index}`}
                    className="cursor-pointer text-[13px]"
                    onClick={() => setSelected(entry)}
                  >
                    <TableCell className="whitespace-nowrap py-2">
                      {entry.ts ? (
                        <DateTooltip
                          date={new Date(entry.ts).toISOString()}
                          className="text-[13px]"
                          live
                        />
                      ) : (
                        '-'
                      )}
                    </TableCell>
                    <TableCell className="py-2">
                      <span className="flex items-center gap-1.5">
                        <span className="font-mono text-[12px] text-foreground">
                          {operationName(entry)}
                        </span>
                        {entry.appName === MONGO_SQL_API_APP_NAME ? (
                          <Badge
                            variant="outline"
                            className="h-5 px-1.5 text-[10px] font-normal text-muted-foreground"
                          >
                            {t('Console')}
                          </Badge>
                        ) : null}
                      </span>
                    </TableCell>
                    <TableCell className="max-w-[200px] truncate py-2">
                      {entry.collection || '-'}
                    </TableCell>
                    <TableCell className="whitespace-nowrap py-2 text-end tabular-nums">
                      {formatMillis(entry.millis)}
                    </TableCell>
                    <TableCell className="py-2">
                      <PlanBadge plan={entry.planSummary} t={t} />
                    </TableCell>
                    <TableCell
                      className={cn(
                        'whitespace-nowrap py-2 text-end tabular-nums',
                        wasteful && 'text-amber-700 dark:text-amber-400',
                      )}
                    >
                      {entry.docsExamined === null
                        ? '-'
                        : entry.docsExamined.toLocaleString(getIntlLocale())}
                    </TableCell>
                    <TableCell className="whitespace-nowrap py-2 text-end tabular-nums">
                      {entry.nreturned === null
                        ? '-'
                        : entry.nreturned.toLocaleString(getIntlLocale())}
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </div>
      )}
      <EntryDetails
        entry={selected}
        onOpenChange={(open) => {
          if (!open) setSelected(null)
        }}
        onExplain={(command) => {
          setSelected(null)
          setExplain(command)
        }}
      />
      <MongoExplainDialog
        open={!!explain}
        onOpenChange={(open) => {
          if (!open) setExplain(null)
        }}
        projectId={projectId}
        databaseId={databaseId}
        command={explain}
      />
    </section>
  )
}

/**
 * Where slow operations come to light: the profiler's settings, index
 * suggestions from what it recorded, and the operations themselves, like the
 * Atlas Query Profiler and Performance Advisor.
 */
export function MongoPerformance({
  projectId,
  databaseId,
}: {
  projectId: string
  databaseId: string
}) {
  const { database } = useMongoDatabase(projectId, databaseId)
  const databaseName = mongoDatabaseName(database)
  const status = useMongoProfilerStatus(projectId, databaseId)
  const advisor = useMongoAdvisor(projectId, databaseId, databaseName)
  const [collection, setCollection] = useState<string>(ALL_COLLECTIONS)
  const [minMillis, setMinMillis] = useState(0)
  const entries = useMongoProfilerEntries(projectId, databaseId, databaseName, {
    limit: ENTRY_LIMIT,
    collection: collection === ALL_COLLECTIONS ? undefined : collection,
    minMillis: minMillis || undefined,
  })

  const refetchStatus = status.refetch
  const refetchAdvisor = advisor.refetch
  const refetchEntries = entries.refetch
  const refresh = useCallback(() => {
    void refetchStatus()
    void refetchAdvisor()
    void refetchEntries()
  }, [refetchAdvisor, refetchEntries, refetchStatus])

  const profiler = status.data
    ? { level: status.data.level, slowms: status.data.slowms }
    : null

  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div className="w-full space-y-8 px-4 py-4 sm:px-6 sm:py-6">
        {PROFILER_AVAILABLE ? (
          <ProfilerSettings projectId={projectId} databaseId={databaseId} />
        ) : (
          <ProfilerUnavailable />
        )}
        <IndexSuggestions
          projectId={projectId}
          databaseId={databaseId}
          databaseName={databaseName}
          profilerOff={profiler?.level === 0}
        />
        <SlowOperations
          projectId={projectId}
          databaseId={databaseId}
          profiler={profiler}
          entries={entries}
          collection={collection}
          onCollectionChange={setCollection}
          minMillis={minMillis}
          onMinMillisChange={setMinMillis}
          onRefresh={refresh}
          isRefreshing={
            status.isFetching || advisor.isFetching || entries.isFetching
          }
        />
      </div>
    </div>
  )
}
