import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { MongoCollationLocalePicker } from './MongoCollationLocalePicker'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  useCreateMongoCollection,
  useMongoCollections,
} from '@/lib/react-query/hooks'
import type { CreateCollectionInput } from '@/lib/mongo/commands'
import { parseShellArray, type EJson } from '@/lib/mongo/ejson'
import { MongoCodeEditor } from './MongoCodeEditor'

type CollectionKind =
  | 'standard'
  | 'timeseries'
  | 'capped'
  | 'clustered'
  | 'view'

const KINDS: { value: CollectionKind; label: string; description: string }[] = [
  {
    value: 'standard',
    label: 'Standard',
    description: 'Documents of any shape, indexed by _id.',
  },
  {
    value: 'timeseries',
    label: 'Time series',
    description: 'Measurements over time, stored in compressed buckets.',
  },
  {
    value: 'capped',
    label: 'Capped',
    description:
      'A fixed-size collection that drops its oldest documents when full.',
  },
  {
    value: 'clustered',
    label: 'Clustered',
    description: 'Documents stored in _id order, for fast range reads and TTL.',
  },
  {
    value: 'view',
    label: 'View',
    description:
      'A read-only result of an aggregation pipeline over another collection.',
  },
]

/** The server's rules for a collection name, checked before sending. */
export function mongoCollectionNameError(
  name: string,
  t: (text: string) => string,
): string | null {
  if (!name) return t('Collection name is required')
  if (name.includes('$')) return t('Collection names cannot contain "$".')
  if (name.includes('\0'))
    return t('Collection names cannot contain null characters.')
  if (name.startsWith('system.'))
    return t('Collection names cannot start with "system.".')
  if (name.startsWith('.') || name.endsWith('.')) {
    return t('Collection names cannot start or end with a period.')
  }
  if (new TextEncoder().encode(name).length > 200) {
    return t('Collection names must be 200 bytes or shorter.')
  }
  return null
}

type MongoCreateCollectionDialogProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  /** Start as a view over this collection with this pipeline. */
  initialView?: { viewOn: string; pipeline: string }
  onCreated: (name: string) => void
}

export function MongoCreateCollectionDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
  initialView,
  onCreated,
}: MongoCreateCollectionDialogProps) {
  const t = useT()
  const createCollection = useCreateMongoCollection(projectId, databaseId)
  const { data: collections } = useMongoCollections(projectId, databaseId)
  const [name, setName] = useState('')
  const [kind, setKind] = useState<CollectionKind>('standard')
  const [timeField, setTimeField] = useState('timestamp')
  const [metaField, setMetaField] = useState('')
  const [granularity, setGranularity] = useState<
    'seconds' | 'minutes' | 'hours'
  >('seconds')
  const [expireAfter, setExpireAfter] = useState('')
  const [cappedSize, setCappedSize] = useState('1048576')
  const [cappedMax, setCappedMax] = useState('')
  const [viewOn, setViewOn] = useState('')
  const [pipeline, setPipeline] = useState('[\n  { $match: {} }\n]')
  const [collationLocale, setCollationLocale] = useState('')
  const [caseInsensitive, setCaseInsensitive] = useState(false)

  // Views can read from collections and from other views.
  const sources = collections ?? []

  // Reset on open; read the initial view by value so a new object each render does not wipe the form.
  const initialViewOn = initialView?.viewOn
  const initialPipeline = initialView?.pipeline
  useEffect(() => {
    if (!open) return
    setName('')
    setKind(initialViewOn !== undefined ? 'view' : 'standard')
    setTimeField('timestamp')
    setMetaField('')
    setGranularity('seconds')
    setExpireAfter('')
    setCappedSize('1048576')
    setCappedMax('')
    setViewOn(initialViewOn ?? '')
    setPipeline(initialPipeline ?? '[\n  { $match: {} }\n]')
    setCollationLocale('')
    setCaseInsensitive(false)
  }, [initialPipeline, initialViewOn, open])

  const trimmedName = name.trim()
  const nameError = trimmedName
    ? mongoCollectionNameError(trimmedName, t)
    : null
  const exists =
    collections?.some((collection) => collection.name === trimmedName) ?? false

  const buildInput = (): CreateCollectionInput => {
    const input: CreateCollectionInput = { name: trimmedName }
    const expire = expireAfter.trim() ? Number(expireAfter) : undefined
    if (expire !== undefined && (!Number.isInteger(expire) || expire < 0)) {
      throw new Error(t('Expire after must be a whole number of seconds.'))
    }
    switch (kind) {
      case 'timeseries':
        if (!timeField.trim()) throw new Error(t('Time field is required'))
        input.timeseries = {
          timeField: timeField.trim(),
          metaField: metaField.trim() || undefined,
          granularity,
        }
        input.expireAfterSeconds = expire
        break
      case 'capped': {
        const size = Number(cappedSize)
        if (!Number.isInteger(size) || size <= 0) {
          throw new Error(t('Maximum size must be a positive number of bytes.'))
        }
        const max = cappedMax.trim() ? Number(cappedMax) : undefined
        if (max !== undefined && (!Number.isInteger(max) || max <= 0)) {
          throw new Error(
            t('Maximum documents must be a positive whole number.'),
          )
        }
        input.capped = { size, max }
        break
      }
      case 'clustered':
        input.clustered = true
        input.expireAfterSeconds = expire
        break
      case 'view': {
        if (!viewOn)
          throw new Error(t('Choose the collection the view reads from.'))
        let stages: EJson[]
        try {
          stages = parseShellArray(pipeline)
        } catch (error) {
          throw new Error(
            getErrorMessage(error, t('The pipeline is not valid.')),
          )
        }
        input.view = { viewOn, pipeline: stages }
        break
      }
      default:
        break
    }
    if (collationLocale.trim()) {
      input.collation = {
        locale: collationLocale.trim(),
        ...(caseInsensitive ? { strength: 2 } : {}),
      }
    }
    return input
  }

  const handleSubmit = async () => {
    const error = mongoCollectionNameError(trimmedName, t)
    if (error) {
      toast.error(error)
      return
    }
    if (exists) {
      toast.error(t('A collection with this name already exists.'))
      return
    }
    let input: CreateCollectionInput
    try {
      input = buildInput()
    } catch (validationError) {
      toast.error(getErrorMessage(validationError))
      return
    }
    try {
      await createCollection.mutateAsync(input)
      toast.success(
        kind === 'view' ? t('View created') : t('Collection created'),
      )
      onOpenChange(false)
      onCreated(trimmedName)
    } catch (createError) {
      toast.error(
        getErrorMessage(createError, t('Failed to create collection')),
      )
    }
  }

  const pending = createCollection.isPending
  const kindInfo = KINDS.find((item) => item.value === kind)

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="p-0 sm:max-w-lg">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>
            {kind === 'view' ? t('Create view') : t('Create collection')}
          </DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              'Collections hold documents. MongoDB also creates one on the first insert.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void handleSubmit()
          }}
        >
          <div className="max-h-[min(60dvh,560px)] space-y-4 overflow-y-auto px-6 pt-4 pb-4">
            <div className="space-y-2">
              <Label
                htmlFor="mongo-collection-name"
                className="text-[12px] font-medium"
              >
                {t('Name')} <span className="text-destructive">*</span>
              </Label>
              <Input
                id="mongo-collection-name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder="orders"
                className="text-[13px]"
                disabled={pending}
                autoFocus
                aria-invalid={Boolean(nameError || exists)}
              />
              {nameError || exists ? (
                <p className="text-[12px] text-destructive">
                  {nameError ??
                    t('A collection with this name already exists.')}
                </p>
              ) : null}
            </div>

            <div className="space-y-2">
              <Label className="text-[12px] font-medium">{t('Type')}</Label>
              <Select
                value={kind}
                onValueChange={(value) => setKind(value as CollectionKind)}
              >
                <SelectTrigger
                  className="h-9 w-full text-[13px]"
                  disabled={pending}
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {KINDS.map((item) => (
                    <SelectItem
                      key={item.value}
                      value={item.value}
                      className="text-[13px]"
                    >
                      {t(item.label)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {kindInfo ? (
                <p className="text-[12px] text-muted-foreground">
                  {t(kindInfo.description)}
                </p>
              ) : null}
            </div>

            {kind === 'timeseries' ? (
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-time-field"
                    className="text-[12px] font-medium"
                  >
                    {t('Time field')}{' '}
                    <span className="text-destructive">*</span>
                  </Label>
                  <Input
                    id="mongo-time-field"
                    value={timeField}
                    onChange={(event) => setTimeField(event.target.value)}
                    className="font-mono text-[13px]"
                    disabled={pending}
                  />
                </div>
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-meta-field"
                    className="text-[12px] font-medium"
                  >
                    {t('Meta field')}
                  </Label>
                  <Input
                    id="mongo-meta-field"
                    value={metaField}
                    onChange={(event) => setMetaField(event.target.value)}
                    placeholder="sensor"
                    className="font-mono text-[13px]"
                    disabled={pending}
                  />
                </div>
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Granularity')}
                  </Label>
                  <Select
                    value={granularity}
                    onValueChange={(value) =>
                      setGranularity(value as typeof granularity)
                    }
                  >
                    <SelectTrigger
                      className="h-9 w-full text-[13px]"
                      disabled={pending}
                    >
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="seconds" className="text-[13px]">
                        {t('Seconds')}
                      </SelectItem>
                      <SelectItem value="minutes" className="text-[13px]">
                        {t('Minutes')}
                      </SelectItem>
                      <SelectItem value="hours" className="text-[13px]">
                        {t('Hours')}
                      </SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <ExpireAfterField
                  value={expireAfter}
                  onChange={setExpireAfter}
                  disabled={pending}
                />
              </div>
            ) : null}

            {kind === 'capped' ? (
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-capped-size"
                    className="text-[12px] font-medium"
                  >
                    {t('Maximum size (bytes)')}{' '}
                    <span className="text-destructive">*</span>
                  </Label>
                  <Input
                    id="mongo-capped-size"
                    value={cappedSize}
                    onChange={(event) => setCappedSize(event.target.value)}
                    inputMode="numeric"
                    className="text-[13px]"
                    disabled={pending}
                  />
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
                    className="text-[13px]"
                    disabled={pending}
                  />
                </div>
              </div>
            ) : null}

            {kind === 'clustered' ? (
              <ExpireAfterField
                value={expireAfter}
                onChange={setExpireAfter}
                disabled={pending}
              />
            ) : null}

            {kind === 'view' ? (
              <>
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Source collection')}{' '}
                    <span className="text-destructive">*</span>
                  </Label>
                  <Select value={viewOn} onValueChange={setViewOn}>
                    <SelectTrigger
                      className="h-9 w-full text-[13px]"
                      disabled={pending}
                    >
                      <SelectValue placeholder={t('Choose a collection')} />
                    </SelectTrigger>
                    <SelectContent>
                      {sources.map((collection) => (
                        <SelectItem
                          key={collection.name}
                          value={collection.name}
                          className="text-[13px]"
                        >
                          {collection.name}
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
                    validate={(text) => parseShellArray(text)}
                    height={160}
                    ariaLabel={t('Pipeline')}
                  />
                </div>
              </>
            ) : null}

            {kind !== 'view' ? (
              <div className="space-y-3 rounded-lg border border-border px-4 py-3">
                <div className="space-y-2">
                  <Label
                    htmlFor="mongo-collation-locale"
                    className="text-[12px] font-medium"
                  >
                    {t('Collation locale')}
                  </Label>
                  <MongoCollationLocalePicker
                    id="mongo-collation-locale"
                    value={collationLocale}
                    onChange={setCollationLocale}
                    disabled={pending}
                  />
                  <p className="text-[12px] text-muted-foreground">
                    {t(
                      'Sets how strings compare and sort by default. Choose none for binary comparison.',
                    )}
                  </p>
                </div>
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <p className="text-[13px] font-medium">
                      {t('Case insensitive')}
                    </p>
                    <p className="text-[12px] text-muted-foreground">
                      {t(
                        'Compare strings without regard to case (strength 2).',
                      )}
                    </p>
                  </div>
                  <Switch
                    checked={caseInsensitive}
                    onCheckedChange={setCaseInsensitive}
                    disabled={pending || !collationLocale.trim()}
                  />
                </div>
              </div>
            ) : null}
          </div>
          <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
              disabled={pending}
            >
              {t('Cancel')}
            </Button>
            <Button
              type="submit"
              disabled={pending || !trimmedName || Boolean(nameError) || exists}
            >
              {t('Create')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}

function ExpireAfterField({
  value,
  onChange,
  disabled,
}: {
  value: string
  onChange: (value: string) => void
  disabled: boolean
}) {
  const t = useT()
  return (
    <div className="space-y-2">
      <Label htmlFor="mongo-expire-after" className="text-[12px] font-medium">
        {t('Expire after (seconds)')}
      </Label>
      <Input
        id="mongo-expire-after"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        inputMode="numeric"
        placeholder={t('Never')}
        className="text-[13px]"
        disabled={disabled}
      />
    </div>
  )
}
