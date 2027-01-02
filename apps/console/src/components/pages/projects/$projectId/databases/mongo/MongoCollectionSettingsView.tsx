import {
  useEffect,
  useMemo,
  useState,
  type ComponentProps,
  type ReactNode,
} from 'react'
import { useNavigate } from '@tanstack/react-router'
import { CheckCircle2, Loader2, XCircle } from 'lucide-react'
import { toast } from 'sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { ConfirmNameDialog } from '@/components/global/shared/ConfirmNameDialog'
import { localizeDigits } from '@/lib/i18n/currency'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { formatBinaryBytes } from '@/lib/utils/byte-display-unit'
import { mongoNav } from '@/lib/mongo-database-routes'
import {
  mongoDatabaseName,
  useDropMongoCollection,
  useMongoCollection,
  useMongoCollections,
  useMongoCollectionStats,
  useMongoDatabase,
  useRenameMongoCollection,
  useUpdateMongoCollection,
  useValidateMongoCollection,
} from '@/lib/react-query/hooks'
import {
  isMongoExecutionCommand,
  type MongoCollectionInfo,
  type MongoCollectionStats,
} from '@/lib/mongo/commands'
import {
  formatShell,
  isEJsonObject,
  numberValue,
  parseShellArray,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { useDatabaseTableOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { useMongoCollectionHeaderSlot } from './_components/MongoCollectionHeaderSlotContext'
import { mongoCollectionNameError } from './_components/MongoCreateCollectionDialog'
import { MongoCodeEditor } from './_components/MongoCodeEditor'

const GRANULARITIES = ['seconds', 'minutes', 'hours'] as const

function Card({
  title,
  description,
  children,
  footer,
}: {
  title: string
  description?: ReactNode
  children?: ReactNode
  footer?: ReactNode
}) {
  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold">{title}</h3>
        {description ? (
          <p className="mt-2 text-[13px] text-muted-foreground">
            {description}
          </p>
        ) : null}
      </div>
      {children ? (
        <>
          <div className="border-t border-border" />
          <div className="px-6 py-4">{children}</div>
        </>
      ) : null}
      {footer ? (
        <div className="flex flex-wrap items-center gap-2 border-t border-border bg-muted/30 px-6 py-4">
          {footer}
        </div>
      ) : null}
    </div>
  )
}

function Detail({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="min-w-0">
      <p className="text-[12px] font-semibold tracking-wider text-muted-foreground uppercase">
        {label}
      </p>
      <div className="mt-1 text-[13px] break-words">{value}</div>
    </div>
  )
}

/** A button that explains, in a tooltip, why it is off. */
function ActionButton({
  disabledReason,
  children,
  ...props
}: ComponentProps<typeof Button> & { disabledReason?: string }) {
  const button = (
    <Button
      size="sm"
      className="h-9 text-[13px]"
      {...props}
      disabled={props.disabled || Boolean(disabledReason)}
    >
      {children}
    </Button>
  )
  if (!disabledReason) return button
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span className="inline-flex">{button}</span>
      </TooltipTrigger>
      <TooltipContent side="top" className="max-w-xs text-xs">
        {disabledReason}
      </TooltipContent>
    </Tooltip>
  )
}

function bytes(value: number | null | undefined): string {
  return value === null || value === undefined ? '-' : formatBinaryBytes(value)
}

function operations(
  stat: MongoCollectionStats['reads'],
  t: (text: string) => string,
): string {
  const ops = stat?.ops ?? 0
  const count = `${ops.toLocaleString(getIntlLocale())} ${ops === 1 ? t('operation') : t('operations')}`
  if (!stat || ops === 0) return count
  const micros = stat.latencyMicros / ops
  const latency =
    micros >= 1000
      ? `${localizeDigits((micros / 1000).toFixed(1))} ms`
      : `${Math.round(micros)} µs`
  return `${count} · ${t('{latency} average').replace('{latency}', latency)}`
}

function typeLabel(
  info: MongoCollectionInfo,
  t: (text: string) => string,
): string {
  if (info.type === 'view') return 'View'
  if (info.type === 'timeseries') return t('Time series')
  if (info.options.capped === true) return t('Capped collection')
  if (isEJsonObject(info.options.clusteredIndex))
    return t('Clustered collection')
  return t('Collection')
}

/** Whether the API runs `renameCollection` and `validate`. */
const RENAME_AVAILABLE = isMongoExecutionCommand('renameCollection')
const VALIDATE_AVAILABLE = isMongoExecutionCommand('validate')

function ValidateResult({ reply }: { reply: EJsonObject }) {
  const t = useT()
  const valid = reply.valid === true
  const list = (value: unknown) =>
    Array.isArray(value)
      ? value.filter((item): item is string => typeof item === 'string')
      : []
  const warnings = list(reply.warnings)
  const errors = list(reply.errors)
  return (
    <div className="space-y-3 rounded-lg border border-border px-4 py-3">
      <div className="flex flex-wrap items-center gap-3 text-[13px]">
        {valid ? (
          <span className="inline-flex items-center gap-1.5 font-medium text-emerald-700 dark:text-emerald-400">
            <CheckCircle2 className="h-4 w-4" />
            {t('No problems found')}
          </span>
        ) : (
          <span className="inline-flex items-center gap-1.5 font-medium text-destructive">
            <XCircle className="h-4 w-4" />
            {t('Problems found')}
          </span>
        )}
        <span className="text-muted-foreground tabular-nums">
          {(numberValue(reply.nrecords) ?? 0).toLocaleString(getIntlLocale())} {t('documents')}{' '}
          · {(numberValue(reply.nIndexes) ?? 0).toLocaleString(getIntlLocale())}{' '}
          {t('indexes checked')}
        </span>
      </div>
      {[
        ...errors.map((text) => ({ text, kind: 'error' as const })),
        ...warnings.map((text) => ({ text, kind: 'warning' as const })),
      ].map((item, index) => (
        <p key={index} className="flex items-start gap-2 text-[12px]">
          <Badge
            variant={item.kind === 'error' ? 'error' : 'warning'}
            className="shrink-0 text-[10px]"
          >
            {item.kind === 'error' ? t('Error') : t('Warning')}
          </Badge>
          <span className="break-words">{item.text}</span>
        </p>
      ))}
    </div>
  )
}

export function MongoCollectionSettingsView({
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
  const nav = mongoNav({ projectId, databaseId })
  const { database } = useMongoDatabase(projectId, databaseId)
  const { data: collections } = useMongoCollections(projectId, databaseId)
  const { collection: info, isLoading } = useMongoCollection(
    projectId,
    databaseId,
    collection,
  )
  const stats = useMongoCollectionStats(
    projectId,
    databaseId,
    collection,
    info?.type,
  )
  const { canWrite, writeTooltip } = useDatabaseTableOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to change this collection.",
    ),
  })
  const writeReason = canWrite ? undefined : writeTooltip

  const updateCollection = useUpdateMongoCollection(projectId, databaseId)
  const renameCollection = useRenameMongoCollection(
    projectId,
    databaseId,
    mongoDatabaseName(database),
  )
  const validateCollection = useValidateMongoCollection(projectId, databaseId)
  const dropCollection = useDropMongoCollection(projectId, databaseId)

  const options = info?.options ?? {}
  const timeseries = isEJsonObject(options.timeseries)
    ? options.timeseries
    : null
  const savedGranularity =
    typeof timeseries?.granularity === 'string'
      ? timeseries.granularity
      : 'seconds'
  const savedExpire = numberValue(options.expireAfterSeconds)
  const savedCappedSize = numberValue(options.size)
  // MongoDB reports a capped collection without a document limit as the
  // int32 maximum (what collMod leaves after `cappedMax: 0`).
  const rawCappedMax = numberValue(options.max)
  const savedCappedMax =
    rawCappedMax === null || rawCappedMax >= 2147483647 ? null : rawCappedMax
  const savedViewOn = typeof options.viewOn === 'string' ? options.viewOn : ''
  const savedPipeline = Array.isArray(options.pipeline)
    ? formatShell(options.pipeline)
    : '[]'
  const isView = info?.type === 'view'
  const isTimeseries = info?.type === 'timeseries'
  const isCapped = options.capped === true
  const isClustered = isEJsonObject(options.clusteredIndex)

  const [name, setName] = useState(collection)
  const [granularity, setGranularity] = useState(savedGranularity)
  const [expire, setExpire] = useState(
    savedExpire === null ? '' : String(savedExpire),
  )
  const [cappedSize, setCappedSize] = useState(
    savedCappedSize === null ? '' : String(savedCappedSize),
  )
  const [cappedMax, setCappedMax] = useState(
    savedCappedMax === null ? '' : String(savedCappedMax),
  )
  const [viewOn, setViewOn] = useState(savedViewOn)
  const [pipeline, setPipeline] = useState(savedPipeline)
  const [fullValidate, setFullValidate] = useState(false)
  const [validateReply, setValidateReply] = useState<EJsonObject | null>(null)
  const [deleteOpen, setDeleteOpen] = useState(false)

  useEffect(() => setName(collection), [collection])
  useEffect(() => setGranularity(savedGranularity), [savedGranularity])
  useEffect(
    () => setExpire(savedExpire === null ? '' : String(savedExpire)),
    [savedExpire],
  )
  useEffect(
    () =>
      setCappedSize(savedCappedSize === null ? '' : String(savedCappedSize)),
    [savedCappedSize],
  )
  useEffect(
    () => setCappedMax(savedCappedMax === null ? '' : String(savedCappedMax)),
    [savedCappedMax],
  )
  useEffect(() => setViewOn(savedViewOn), [savedViewOn])
  useEffect(() => setPipeline(savedPipeline), [savedPipeline])

  // Settings has no header actions, like a MySQL table's settings.
  useMongoCollectionHeaderSlot({})

  const pipelineParsed = useMemo(() => {
    try {
      return parseShellArray(pipeline)
    } catch {
      return null
    }
  }, [pipeline])

  const update = async (changes: EJsonObject, success: string) => {
    try {
      await updateCollection.mutateAsync({ collection, changes })
      toast.success(success)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to update collection')))
    }
  }

  const nameError =
    name.trim() === collection ? null : mongoCollectionNameError(name.trim(), t)
  const nameTaken = (collections ?? []).some(
    (item) => item.name === name.trim() && item.name !== collection,
  )
  const renameReason =
    writeReason ??
    (isView
      ? t(
          'Views cannot be renamed. Create a view with the new name and delete this one.',
        )
      : isTimeseries
        ? t('Time series collections cannot be renamed.')
        : !RENAME_AVAILABLE
          ? t(
              'Renaming needs the renameCollection command, which the Console cannot run on this database. Connect with mongosh to rename the collection.',
            )
          : undefined)
  const validateReason = VALIDATE_AVAILABLE
    ? undefined
    : t(
        'Checking needs the validate command, which the Console cannot run on this database. Connect with mongosh and run db.collection.validate().',
      )

  const handleRename = async () => {
    const next = name.trim()
    if (!next || next === collection || nameError || nameTaken) return
    try {
      await renameCollection.mutateAsync({ from: collection, to: next })
      toast.success(t('Collection renamed'))
      void navigate({
        ...nav.collection({ collectionId: next }).settings(),
        replace: true,
      })
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to rename collection')))
    }
  }

  const handleValidate = async () => {
    setValidateReply(null)
    try {
      const reply = await validateCollection.mutateAsync({
        collection,
        full: fullValidate,
      })
      setValidateReply(reply ?? {})
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to check collection')))
    }
  }

  const handleDelete = async () => {
    try {
      await dropCollection.mutateAsync(collection)
      toast.success(isView ? t('View deleted') : t('Collection deleted'))
      setDeleteOpen(false)
      void navigate({ ...nav.root(), replace: true })
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to delete collection')))
    }
  }

  if (isLoading || !info) {
    return (
      <div className="flex flex-1 items-center justify-center text-[13px] text-muted-foreground">
        {isLoading ? t('Loading collection…') : t('Collection not found')}
      </div>
    )
  }

  const statsData = stats.data
  const collation = isEJsonObject(options.collation) ? options.collation : null
  const expireNumber = expire.trim() === '' ? null : Number(expire)
  const expireValid =
    expireNumber === null ||
    (Number.isInteger(expireNumber) && expireNumber >= 0)
  const granularityIndex = GRANULARITIES.indexOf(
    savedGranularity as (typeof GRANULARITIES)[number],
  )
  const cappedSizeNumber = Number(cappedSize)
  const cappedMaxNumber = cappedMax.trim() === '' ? 0 : Number(cappedMax)
  const cappedValid =
    Number.isInteger(cappedSizeNumber) &&
    cappedSizeNumber > 0 &&
    Number.isInteger(cappedMaxNumber) &&
    cappedMaxNumber >= 0

  return (
    <TooltipProvider delayDuration={0}>
      <div className="min-h-0 w-full flex-1 overflow-y-auto px-4 py-4 sm:px-6">
        <div className="mx-auto w-full max-w-7xl space-y-6">
          <Card title={t('Collection details')}>
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
              <Detail label={t('Type')} value={typeLabel(info, t)} />
              {isView ? (
                <Detail
                  label={t('Source')}
                  value={
                    <code className="font-mono text-[12px]">{savedViewOn}</code>
                  }
                />
              ) : (
                <>
                  <Detail
                    label={t('Documents')}
                    value={
                      statsData?.count === null || !statsData
                        ? '-'
                        : statsData.count.toLocaleString(getIntlLocale())
                    }
                  />
                  <Detail
                    label={t('Data size')}
                    value={bytes(statsData?.size)}
                  />
                  <Detail
                    label={t('Storage size')}
                    value={bytes(statsData?.storageSize)}
                  />
                  <Detail
                    label={t('Average document size')}
                    value={bytes(
                      statsData?.avgObjSize ??
                        (statsData?.size && statsData.count
                          ? Math.round(statsData.size / statsData.count)
                          : null),
                    )}
                  />
                  <Detail
                    label={t('Indexes')}
                    value={
                      statsData?.nindexes === null || !statsData
                        ? '-'
                        : statsData.nindexes.toLocaleString(getIntlLocale())
                    }
                  />
                  <Detail
                    label={t('Index size')}
                    value={bytes(statsData?.totalIndexSize)}
                  />
                  <Detail
                    label={t('Reusable space')}
                    value={bytes(statsData?.freeStorageSize)}
                  />
                </>
              )}
              {collation ? (
                <Detail
                  label={t('Collation')}
                  value={
                    <code className="font-mono text-[12px]">
                      {numberValue(collation.strength) !== null
                        ? t('{locale}, strength {strength}')
                            .replace('{locale}', String(collation.locale ?? ''))
                            .replace(
                              '{strength}',
                              String(numberValue(collation.strength)),
                            )
                        : String(collation.locale ?? '')}
                    </code>
                  }
                />
              ) : null}
              {isTimeseries && timeseries ? (
                <>
                  <Detail
                    label={t('Time field')}
                    value={
                      <code className="font-mono text-[12px]">
                        {String(timeseries.timeField ?? '')}
                      </code>
                    }
                  />
                  <Detail
                    label={t('Meta field')}
                    value={
                      typeof timeseries.metaField === 'string' ? (
                        <code className="font-mono text-[12px]">
                          {timeseries.metaField}
                        </code>
                      ) : (
                        '-'
                      )
                    }
                  />
                </>
              ) : null}
            </div>
          </Card>

          {!isView && statsData ? (
            <Card
              title={t('Activity')}
              description={t(
                'Operations on this collection since the database server last started.',
              )}
            >
              <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <Detail
                  label={t('Reads')}
                  value={operations(statsData.reads, t)}
                />
                <Detail
                  label={t('Writes')}
                  value={operations(statsData.writes, t)}
                />
                <Detail
                  label={t('Commands')}
                  value={operations(statsData.commands, t)}
                />
                <Detail
                  label={t('Collection scans')}
                  value={
                    statsData.collectionScans === null
                      ? '-'
                      : statsData.collectionScans.toLocaleString(getIntlLocale())
                  }
                />
              </div>
            </Card>
          ) : null}

          {isView ? (
            <Card
              title={t('View definition')}
              description={t(
                'The source collection and the pipeline the view runs on every read.',
              )}
              footer={
                <ActionButton
                  disabledReason={
                    writeReason ??
                    (pipelineParsed === null
                      ? t('Fix the pipeline before saving.')
                      : undefined)
                  }
                  disabled={
                    updateCollection.isPending ||
                    (viewOn === savedViewOn && pipeline === savedPipeline)
                  }
                  onClick={() =>
                    pipelineParsed &&
                    void update(
                      { viewOn, pipeline: pipelineParsed },
                      t('View updated'),
                    )
                  }
                >
                  {t('Update')}
                </ActionButton>
              }
            >
              <div className="space-y-4">
                <div className="max-w-sm space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Source')}
                  </Label>
                  <Select value={viewOn} onValueChange={setViewOn}>
                    <SelectTrigger className="h-9 w-full text-[13px]">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {(collections ?? [])
                        .filter((item) => item.name !== collection)
                        .map((item) => (
                          <SelectItem
                            key={item.name}
                            value={item.name}
                            className="text-[13px]"
                          >
                            {item.name}
                          </SelectItem>
                        ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Pipeline')}
                  </Label>
                  <MongoCodeEditor
                    value={pipeline}
                    onChange={setPipeline}
                    validate={(text) => {
                      parseShellArray(text)
                    }}
                    collections={(collections ?? []).map((item) => item.name)}
                    height={260}
                    ariaLabel={t('Pipeline')}
                  />
                </div>
              </div>
            </Card>
          ) : null}

          {isTimeseries ? (
            <Card
              title={t('Time series')}
              description={t(
                'Granularity can only move to a coarser unit. Documents older than the expiry are deleted automatically.',
              )}
              footer={
                <ActionButton
                  disabledReason={
                    writeReason ??
                    (!expireValid
                      ? t('Expire after must be a whole number of seconds.')
                      : undefined)
                  }
                  disabled={
                    updateCollection.isPending ||
                    (granularity === savedGranularity &&
                      expireNumber === savedExpire)
                  }
                  onClick={() => {
                    const changes: EJsonObject = {}
                    if (granularity !== savedGranularity)
                      changes.timeseries = { granularity }
                    if (expireNumber !== savedExpire)
                      changes.expireAfterSeconds = expireNumber ?? 'off'
                    void update(changes, t('Time series settings updated'))
                  }}
                >
                  {t('Update')}
                </ActionButton>
              }
            >
              <div className="grid max-w-2xl gap-4 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Granularity')}
                  </Label>
                  <Select value={granularity} onValueChange={setGranularity}>
                    <SelectTrigger className="h-9 w-full text-[13px]">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {GRANULARITIES.map((item, index) => (
                        <SelectItem
                          key={item}
                          value={item}
                          disabled={
                            granularityIndex >= 0 && index < granularityIndex
                          }
                          className="text-[13px]"
                        >
                          {t(item.charAt(0).toUpperCase() + item.slice(1))}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-ts-expire"
                    className="text-[12px] font-medium"
                  >
                    {t('Expire after')}
                  </Label>
                  <div className="relative">
                    <Input
                      id="mongo-ts-expire"
                      value={expire}
                      onChange={(event) => setExpire(event.target.value)}
                      inputMode="numeric"
                      placeholder={t('Never')}
                      className="h-9 pe-20 font-mono text-[13px]"
                    />
                    <span className="pointer-events-none absolute end-3 top-[9px] text-[12px] text-muted-foreground">
                      {t('seconds')}
                    </span>
                  </div>
                </div>
              </div>
            </Card>
          ) : null}

          {isClustered && !isTimeseries ? (
            <Card
              title={t('Expire documents')}
              description={t(
                'Delete documents whose clustered _id date is older than this. Leave empty to keep documents.',
              )}
              footer={
                <ActionButton
                  disabledReason={
                    writeReason ??
                    (!expireValid
                      ? t('Expire after must be a whole number of seconds.')
                      : undefined)
                  }
                  disabled={
                    updateCollection.isPending || expireNumber === savedExpire
                  }
                  onClick={() =>
                    void update(
                      { expireAfterSeconds: expireNumber ?? 'off' },
                      t('Expiry updated'),
                    )
                  }
                >
                  {t('Update')}
                </ActionButton>
              }
            >
              <div className="relative max-w-56">
                <Input
                  value={expire}
                  onChange={(event) => setExpire(event.target.value)}
                  inputMode="numeric"
                  placeholder={t('Never')}
                  aria-label={t('Expire after')}
                  className="h-9 pe-20 font-mono text-[13px]"
                />
                <span className="pointer-events-none absolute end-3 top-[9px] text-[12px] text-muted-foreground">
                  {t('seconds')}
                </span>
              </div>
            </Card>
          ) : null}

          {isCapped ? (
            <Card
              title={t('Capped size')}
              description={t(
                'When the collection reaches either limit, the oldest documents are removed to make room.',
              )}
              footer={
                <ActionButton
                  disabledReason={
                    writeReason ??
                    (!cappedValid
                      ? t('Enter whole numbers; the size must be above zero.')
                      : undefined)
                  }
                  disabled={
                    updateCollection.isPending ||
                    (cappedSizeNumber === savedCappedSize &&
                      cappedMaxNumber === (savedCappedMax ?? 0))
                  }
                  onClick={() =>
                    void update(
                      {
                        cappedSize: cappedSizeNumber,
                        cappedMax: cappedMaxNumber,
                      },
                      t('Capped size updated'),
                    )
                  }
                >
                  {t('Update')}
                </ActionButton>
              }
            >
              <div className="grid max-w-2xl gap-4 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-capped-size"
                    className="text-[12px] font-medium"
                  >
                    {t('Maximum size')}
                  </Label>
                  <div className="relative">
                    <Input
                      id="mongo-capped-size"
                      value={cappedSize}
                      onChange={(event) => setCappedSize(event.target.value)}
                      inputMode="numeric"
                      className="h-9 pe-16 font-mono text-[13px]"
                    />
                    <span className="pointer-events-none absolute end-3 top-[9px] text-[12px] text-muted-foreground">
                      {t('bytes')}
                    </span>
                  </div>
                  <p className="text-[12px] text-muted-foreground">
                    {Number.isFinite(cappedSizeNumber) && cappedSizeNumber > 0
                      ? formatBinaryBytes(cappedSizeNumber)
                      : ''}
                  </p>
                </div>
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-capped-max"
                    className="text-[12px] font-medium"
                  >
                    {t('Maximum documents')}
                  </Label>
                  <Input
                    id="mongo-capped-max"
                    value={cappedMax}
                    onChange={(event) => setCappedMax(event.target.value)}
                    inputMode="numeric"
                    placeholder={t('No limit')}
                    className="h-9 font-mono text-[13px]"
                  />
                </div>
              </div>
            </Card>
          ) : null}

          <Card
            title={isView ? t('View name') : t('Rename collection')}
            description={t(
              'Applications that use the old name stop finding the collection after a rename.',
            )}
            footer={
              <ActionButton
                disabledReason={
                  renameReason ??
                  nameError ??
                  (nameTaken
                    ? t('A collection with this name already exists.')
                    : undefined)
                }
                disabled={
                  renameCollection.isPending ||
                  name.trim() === collection ||
                  !name.trim()
                }
                onClick={() => void handleRename()}
              >
                {t('Update')}
              </ActionButton>
            }
          >
            <div className="max-w-md space-y-2">
              <Label
                htmlFor="mongo-collection-name"
                className="text-[12px] font-medium"
              >
                {t('Name')}
              </Label>
              <Input
                id="mongo-collection-name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                disabled={Boolean(renameReason)}
                className="h-9 font-mono text-[13px]"
              />
            </div>
          </Card>

          {!isView ? (
            <Card
              title={t('Check collection')}
              description={t(
                'Scan the collection and its indexes for corruption and inconsistencies. The standard check runs in the background without blocking reads and writes. The full check is slower and locks the collection while it runs.',
              )}
              footer={
                <>
                  <ActionButton
                    variant="outline"
                    disabledReason={validateReason}
                    disabled={validateCollection.isPending}
                    onClick={() => void handleValidate()}
                  >
                    {validateCollection.isPending ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : null}
                    {t('Check collection')}
                  </ActionButton>
                  <div className="ms-2 flex items-center gap-2">
                    <Switch
                      id="mongo-validate-full"
                      checked={fullValidate}
                      onCheckedChange={setFullValidate}
                      disabled={Boolean(validateReason)}
                    />
                    <Label
                      htmlFor="mongo-validate-full"
                      className="text-[13px] font-normal"
                    >
                      {t('Full check')}
                    </Label>
                  </div>
                </>
              }
            >
              {validateReply ? (
                <ValidateResult reply={validateReply} />
              ) : (
                <p className="text-[13px] text-muted-foreground">
                  {validateReason ?? t('Run a check to see the result here.')}
                </p>
              )}
            </Card>
          ) : null}

          <Card
            title={isView ? t('Delete view') : t('Delete collection')}
            description={
              isView
                ? t(
                    'Delete the view. The documents in its source collection stay.',
                  )
                : t(
                    'Permanently delete the collection, its documents and its indexes. This action cannot be undone.',
                  )
            }
            footer={
              <ActionButton
                variant="destructive"
                disabledReason={writeReason}
                onClick={() => setDeleteOpen(true)}
              >
                {isView ? t('Delete view') : t('Delete collection')}
              </ActionButton>
            }
          />
        </div>
      </div>

      <ConfirmNameDialog
        open={deleteOpen}
        onOpenChange={setDeleteOpen}
        title={isView ? t('Delete view') : t('Delete collection')}
        description={
          <>
            {t('Are you sure you want to delete')} <strong>{collection}</strong>
            ?{' '}
            {isView
              ? t('The documents in its source collection stay.')
              : t('All of its documents and indexes are permanently removed.')}
          </>
        }
        confirmValue={collection}
        confirmPlaceholder={collection}
        onConfirm={() => void handleDelete()}
        isConfirming={dropCollection.isPending}
      />
    </TooltipProvider>
  )
}
