import { useMemo, useState, type ReactNode } from 'react'
import { AlertCircle, Clock, Plus, X } from 'lucide-react'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { Button } from '@/components/ui/button'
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
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { formatBinaryBytes } from '@/lib/utils/byte-display-unit'
import {
  getNativeIndexBuildEstimate,
  type NativeIndexBuildSeverity,
} from '@/lib/databases/native-index-build-estimate'
import {
  useCreateMongoIndex,
  useMongoCollection,
  useMongoCollectionStats,
} from '@/lib/react-query/hooks'
import {
  createIndexesCommand,
  defaultIndexName,
  type CreateIndexInput,
  type MongoIndexKeyValue,
} from '@/lib/mongo/commands'
import {
  formatShell,
  parseShellDocument,
  quoteShellString,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { MongoQueryInput } from './MongoCodeEditor'

type KeyKind = '1' | '-1' | 'text' | '2dsphere' | '2d' | 'hashed' | 'wildcard'

const KEY_KINDS: { value: KeyKind; label: string }[] = [
  { value: '1', label: 'Ascending' },
  { value: '-1', label: 'Descending' },
  { value: 'text', label: 'Text' },
  { value: '2dsphere', label: '2dsphere' },
  { value: '2d', label: '2d' },
  { value: 'hashed', label: 'Hashed' },
  { value: 'wildcard', label: 'Wildcard' },
]

const TEXT_LANGUAGES = [
  'none',
  'english',
  'french',
  'german',
  'spanish',
  'italian',
  'portuguese',
  'dutch',
  'russian',
  'swedish',
  'danish',
  'norwegian',
  'finnish',
  'turkish',
  'hungarian',
  'romanian',
] as const

/** Key types MongoDB builds with a special access method. One index can use one of them. */
const SPECIAL_KINDS: KeyKind[] = [
  'text',
  '2dsphere',
  '2d',
  'hashed',
  'wildcard',
]

const COLLATION_STRENGTHS: { value: string; label: string }[] = [
  { value: '1', label: '1: base letters only' },
  { value: '2', label: '2: ignore case' },
  { value: '3', label: '3: case and accents' },
  { value: '4', label: '4: also punctuation that levels 1 to 3 ignore' },
  { value: '5', label: '5: identical, ties broken by code point' },
]

const BUILD_TITLES: Record<NativeIndexBuildSeverity, string> = {
  moderate: 'Index build may take a few minutes on this collection',
  significant: 'Index build may take considerable time on this collection',
  major: 'Index build may take a long time on this collection',
}

type KeyRow = { id: number; field: string; kind: KeyKind }

let nextKeyId = 1
const newKey = (): KeyRow => ({ id: nextKeyId++, field: '', kind: '1' })

/** The index key document entry for one row. A wildcard covers a path or every field. */
function keyPart(row: KeyRow): { field: string; value: MongoIndexKeyValue } {
  const field = row.field.trim()
  if (row.kind === 'wildcard') {
    const path = field.endsWith('.$**') ? field.slice(0, -4) : field
    return { field: path && path !== '$**' ? `${path}.$**` : '$**', value: 1 }
  }
  return {
    field,
    value: row.kind === '1' ? 1 : row.kind === '-1' ? -1 : row.kind,
  }
}

function parseOptionalDocument(text: string): EJsonObject | undefined {
  const trimmed = text.trim()
  if (!trimmed || trimmed === '{}') return undefined
  return parseShellDocument(trimmed)
}

export function MongoIndexDrawer({
  open,
  onOpenChange,
  projectId,
  databaseId,
  collection,
  fields,
  initialKeys,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  collection: string
  fields: string[]
  /** Keys to start from, such as a suggested index. */
  initialKeys?: { field: string; value: 1 | -1 }[]
}) {
  const t = useT()
  const createIndex = useCreateMongoIndex(projectId, databaseId)
  const [keys, setKeys] = useState<KeyRow[]>(() => [newKey()])
  const [name, setName] = useState('')
  const [unique, setUnique] = useState(false)
  const [sparse, setSparse] = useState(false)
  const [hidden, setHidden] = useState(false)
  const [ttlEnabled, setTtlEnabled] = useState(false)
  const [ttl, setTtl] = useState('86400')
  const [partial, setPartial] = useState('')
  const [collationLocale, setCollationLocale] = useState('')
  const [collationStrength, setCollationStrength] = useState('3')
  const [wildcardProjection, setWildcardProjection] = useState('')
  const [weights, setWeights] = useState('')
  const [language, setLanguage] = useState<string>('english')

  // A fresh form, from the given keys, each time the drawer opens. Starting
  // from closed also resets a drawer that mounts open.
  const [wasOpen, setWasOpen] = useState(false)
  if (open !== wasOpen) {
    setWasOpen(open)
    if (open) {
      setKeys(
        initialKeys?.length
          ? initialKeys.map((key) => ({
              id: nextKeyId++,
              field: key.field,
              kind: key.value === -1 ? '-1' : '1',
            }))
          : [newKey()],
      )
      setName('')
      setUnique(false)
      setSparse(false)
      setHidden(false)
      setTtlEnabled(false)
      setTtl('86400')
      setPartial('')
      setCollationLocale('')
      setCollationStrength('3')
      setWildcardProjection('')
      setWeights('')
      setLanguage('english')
    }
  }

  const kinds = keys.map((row) => row.kind)
  const hasText = kinds.includes('text')
  const hasWildcard = kinds.includes('wildcard')
  const hasHashed = kinds.includes('hashed')
  const singleOrdered =
    keys.length === 1 && (kinds[0] === '1' || kinds[0] === '-1')
  // Text and 2d indexes compare strings by binary value only.
  const collationUnsupported = hasText || kinds.includes('2d')
  // wildcardProjection is only allowed with a key of exactly { $**: 1 }.
  const allFieldsWildcard =
    hasWildcard &&
    keys.some((row) => row.kind === 'wildcard' && keyPart(row).field === '$**')

  const { input, error } = useMemo((): {
    input: CreateIndexInput | null
    error: string | null
  } => {
    const filled = keys.filter(
      (row) => row.field.trim() || row.kind === 'wildcard',
    )
    if (filled.length === 0)
      return { input: null, error: t('Add at least one field.') }
    const parts = filled.map(keyPart)
    const names = parts.map((part) => part.field)
    if (new Set(names).size !== names.length) {
      return {
        input: null,
        error: t('Each field can appear once in an index.'),
      }
    }
    const filledKinds = filled.map((row) => row.kind)
    const special = new Set(
      filledKinds.filter((kind) => SPECIAL_KINDS.includes(kind)),
    )
    if (special.size > 1) {
      return {
        input: null,
        error: t(
          'An index can use only one of the text, 2dsphere, 2d, hashed and wildcard types.',
        ),
      }
    }
    if (filledKinds.filter((kind) => kind === 'hashed').length > 1) {
      return {
        input: null,
        error: t('An index can have only one hashed field.'),
      }
    }
    if (filledKinds.filter((kind) => kind === 'wildcard').length > 1) {
      return {
        input: null,
        error: t('An index can have only one wildcard field.'),
      }
    }
    if (filledKinds.includes('2d') && filledKinds[0] !== '2d') {
      return {
        input: null,
        error: t('A 2d field must come first in the index.'),
      }
    }
    if (
      hasWildcard &&
      filled.length > 1 &&
      parts.some((part) => part.field === '$**')
    ) {
      return {
        input: null,
        error: t(
          'A wildcard on every field ($**) cannot be combined with other keys.',
        ),
      }
    }
    if (ttlEnabled && !singleOrdered) {
      return {
        input: null,
        error: t(
          'A TTL index needs exactly one ascending or descending field.',
        ),
      }
    }
    if (ttlEnabled && parts[0]?.field === '_id') {
      return {
        input: null,
        error: t('A TTL index cannot be on the _id field.'),
      }
    }
    if (sparse && !hasWildcard && partial.trim() && partial.trim() !== '{}') {
      return {
        input: null,
        error: t('Use either a partial filter or sparse, not both.'),
      }
    }
    const next: CreateIndexInput = { key: parts }
    if (name.trim()) next.name = name.trim()
    if (unique && !hasText && !hasHashed && !hasWildcard) next.unique = true
    if (sparse && !hasWildcard) next.sparse = true
    if (hidden) next.hidden = true
    if (ttlEnabled) {
      const seconds = Number(ttl)
      if (!Number.isInteger(seconds) || seconds < 0) {
        return {
          input: null,
          error: t('Expire after must be a whole number of seconds.'),
        }
      }
      next.expireAfterSeconds = seconds
    }
    try {
      const partialFilter = parseOptionalDocument(partial)
      if (partialFilter) next.partialFilterExpression = partialFilter
    } catch (parseError) {
      return {
        input: null,
        error: `${t('Partial filter')}: ${getErrorMessage(parseError)}`,
      }
    }
    if (collationLocale.trim() && !collationUnsupported) {
      next.collation = {
        locale: collationLocale.trim(),
        strength: Number(collationStrength),
      }
    }
    if (allFieldsWildcard) {
      try {
        const projection = parseOptionalDocument(wildcardProjection)
        if (projection) next.wildcardProjection = projection
      } catch (parseError) {
        return {
          input: null,
          error: `${t('Wildcard projection')}: ${getErrorMessage(parseError)}`,
        }
      }
    }
    if (hasText) {
      try {
        const parsedWeights = parseOptionalDocument(weights)
        if (parsedWeights) next.weights = parsedWeights
      } catch (parseError) {
        return {
          input: null,
          error: `${t('Weights')}: ${getErrorMessage(parseError)}`,
        }
      }
      next.defaultLanguage = language
    }
    return { input: next, error: null }
  }, [
    allFieldsWildcard,
    collationLocale,
    collationStrength,
    collationUnsupported,
    hasHashed,
    hasText,
    hasWildcard,
    hidden,
    keys,
    language,
    name,
    partial,
    singleOrdered,
    sparse,
    t,
    ttl,
    ttlEnabled,
    unique,
    weights,
    wildcardProjection,
  ])

  const preview = useMemo(() => {
    if (!input) return null
    const command = createIndexesCommand(collection, input)
    const [spec] = command.indexes as EJsonObject[]
    const { key, ...options } = spec
    const indent = (text: string) => text.split('\n').join('\n  ')
    return `db.getCollection(${quoteShellString(collection)}).createIndex(\n  ${indent(formatShell(key))},\n  ${indent(formatShell(options))}\n)`
  }, [collection, input])

  const updateKey = (id: number, patch: Partial<KeyRow>) =>
    setKeys((current) =>
      current.map((row) => (row.id === id ? { ...row, ...patch } : row)),
    )

  const handleSubmit = async () => {
    if (!input) return
    try {
      await createIndex.mutateAsync({ collection, index: input })
      toast.success(t('Index created'))
      onOpenChange(false)
    } catch (submitError) {
      toast.error(getErrorMessage(submitError, t('Failed to create index')))
    }
  }

  const uniqueUnsupported = hasText || hasHashed || hasWildcard
  const hasPartial = Boolean(partial.trim()) && partial.trim() !== '{}'

  return (
    <BaseDrawer
      open={open}
      onOpenChange={(next) => !createIndex.isPending && onOpenChange(next)}
      title={t('Create index')}
      description={t(
        'Choose the fields to index and how. MongoDB builds the index without blocking reads and writes.',
      )}
      maxWidth="sm:max-w-xl"
    >
      <>
        <div className="border-t border-border" />
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void handleSubmit()
          }}
          className="flex min-h-0 flex-1 flex-col"
        >
          <div className="flex-1 space-y-5 overflow-y-auto px-6 pt-4 pb-4">
            <div className="space-y-2">
              <Label className="text-[12px] font-medium">
                {t('Fields')} <span className="text-destructive">*</span>
              </Label>
              <p className="text-[11px] text-muted-foreground">
                {t(
                  'Fields in index order. Put equality fields first, then sort fields, then range fields.',
                )}
              </p>
              <div className="space-y-2">
                {keys.map((row, index) => (
                  <div key={row.id} className="flex items-center gap-2">
                    <Input
                      value={row.field}
                      onChange={(event) =>
                        updateKey(row.id, { field: event.target.value })
                      }
                      placeholder={
                        row.kind === 'wildcard'
                          ? t('All fields')
                          : t('Field path')
                      }
                      list="mongo-index-fields"
                      aria-label={t('Field {number}').replace(
                        '{number}',
                        String(index + 1),
                      )}
                      className="h-9 flex-1 font-mono text-[13px]"
                    />
                    <Select
                      value={row.kind}
                      onValueChange={(kind) =>
                        updateKey(row.id, { kind: kind as KeyKind })
                      }
                    >
                      <SelectTrigger
                        className="h-9 w-36 text-[13px]"
                        aria-label={t('Index type')}
                      >
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        {KEY_KINDS.map((kind) => (
                          <SelectItem
                            key={kind.value}
                            value={kind.value}
                            className="text-[13px]"
                          >
                            {t(kind.label)}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon"
                      className="h-9 w-9 shrink-0"
                      aria-label={t('Remove field')}
                      disabled={keys.length === 1}
                      onClick={() =>
                        setKeys((current) =>
                          current.filter((item) => item.id !== row.id),
                        )
                      }
                    >
                      <X className="h-4 w-4" />
                    </Button>
                  </div>
                ))}
                <datalist id="mongo-index-fields">
                  {fields.map((field) => (
                    <option key={field} value={field} />
                  ))}
                </datalist>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-8 gap-1.5 text-[13px]"
                  onClick={() => setKeys((current) => [...current, newKey()])}
                >
                  <Plus className="h-3.5 w-3.5" />
                  {t('Add field')}
                </Button>
              </div>
            </div>

            <div className="space-y-2">
              <Label
                htmlFor="mongo-index-name"
                className="text-[12px] font-medium"
              >
                {t('Name')}
              </Label>
              <Input
                id="mongo-index-name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder={input ? defaultIndexName(input.key) : 'field_1'}
                className="h-9 font-mono text-[13px]"
              />
            </div>

            <div className="divide-y divide-border rounded-lg border border-border">
              <OptionRow
                id="mongo-index-unique"
                label={t('Unique')}
                description={
                  uniqueUnsupported
                    ? t('Text, hashed and wildcard indexes cannot be unique.')
                    : t(
                        'Reject documents that repeat a value already in the index.',
                      )
                }
                checked={unique && !uniqueUnsupported}
                onCheckedChange={setUnique}
                disabled={uniqueUnsupported}
              />
              <OptionRow
                id="mongo-index-sparse"
                label={t('Sparse')}
                description={
                  hasWildcard
                    ? t('Wildcard indexes cannot be sparse.')
                    : t(
                        'Leave out documents that do not have the indexed fields.',
                      )
                }
                checked={sparse && !hasWildcard}
                onCheckedChange={setSparse}
                disabled={hasWildcard}
              />
              <OptionRow
                id="mongo-index-hidden"
                label={t('Hidden')}
                description={t(
                  'Build the index but keep the query planner from using it, to test dropping it safely.',
                )}
                checked={hidden}
                onCheckedChange={setHidden}
              />
              <OptionRow
                id="mongo-index-ttl"
                label={t('Time to live')}
                description={t(
                  'Delete documents automatically once the date in the field is older than this.',
                )}
                checked={ttlEnabled}
                onCheckedChange={setTtlEnabled}
                disabled={!singleOrdered}
              >
                {ttlEnabled ? (
                  <div className="relative mt-3 max-w-56">
                    <Input
                      value={ttl}
                      onChange={(event) => setTtl(event.target.value)}
                      inputMode="numeric"
                      aria-label={t('Expire after')}
                      className="h-9 pe-20 font-mono text-[13px]"
                    />
                    <span className="pointer-events-none absolute end-3 top-[9px] text-[12px] text-muted-foreground">
                      {t('seconds')}
                    </span>
                  </div>
                ) : null}
              </OptionRow>
            </div>

            <div className="space-y-2">
              <Label className="text-[12px] font-medium">
                {t('Partial filter')}
              </Label>
              <p className="text-[11px] text-muted-foreground">
                {t(
                  'Index only the documents that match this filter. Smaller index, and queries must include the filter to use it.',
                )}
              </p>
              <MongoQueryInput
                value={partial}
                onChange={setPartial}
                validate={(text) => {
                  parseOptionalDocument(text)
                }}
                fields={fields}
                placeholder="{ status: { $eq: 'active' } }"
                ariaLabel={t('Partial filter')}
              />
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-2">
                <Label
                  htmlFor="mongo-index-collation"
                  className="text-[12px] font-medium"
                >
                  {t('Collation locale')}
                </Label>
                <MongoCollationLocalePicker
                  id="mongo-index-collation"
                  value={collationUnsupported ? '' : collationLocale}
                  onChange={setCollationLocale}
                  disabled={collationUnsupported}
                />
              </div>
              <div className="space-y-2">
                <Label className="text-[12px] font-medium">
                  {t('Collation strength')}
                </Label>
                <Select
                  value={collationStrength}
                  onValueChange={setCollationStrength}
                  disabled={collationUnsupported || !collationLocale.trim()}
                >
                  <SelectTrigger className="h-9 w-full text-[13px]">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {COLLATION_STRENGTHS.map((item) => (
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
              </div>
              {collationUnsupported ? (
                <p className="text-[11px] text-muted-foreground sm:col-span-2">
                  {t(
                    'Text and 2d indexes compare strings by binary value and do not support collation.',
                  )}
                </p>
              ) : null}
            </div>

            {hasText ? (
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Default language')}
                  </Label>
                  <Select value={language} onValueChange={setLanguage}>
                    <SelectTrigger className="h-9 w-full text-[13px]">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {TEXT_LANGUAGES.map((item) => (
                        <SelectItem
                          key={item}
                          value={item}
                          className="text-[13px]"
                        >
                          {item}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                </div>
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Weights')}
                  </Label>
                  <MongoQueryInput
                    value={weights}
                    onChange={setWeights}
                    validate={(text) => {
                      parseOptionalDocument(text)
                    }}
                    placeholder="{ title: 10, body: 1 }"
                    ariaLabel={t('Weights')}
                  />
                </div>
              </div>
            ) : null}

            {allFieldsWildcard ? (
              <div className="space-y-2">
                <Label className="text-[12px] font-medium">
                  {t('Wildcard projection')}
                </Label>
                <p className="text-[11px] text-muted-foreground">
                  {t(
                    'Include or exclude paths from a wildcard index on every field.',
                  )}
                </p>
                <MongoQueryInput
                  value={wildcardProjection}
                  onChange={setWildcardProjection}
                  validate={(text) => {
                    parseOptionalDocument(text)
                  }}
                  fields={fields}
                  placeholder="{ 'metadata.internal': 0 }"
                  ariaLabel={t('Wildcard projection')}
                />
              </div>
            ) : null}

            {preview ? (
              <div className="space-y-2">
                <Label className="text-[12px] font-medium">
                  {t('Command')}
                </Label>
                <CodeBlock
                  code={preview}
                  language="javascript"
                  className="text-[12px]"
                />
              </div>
            ) : null}
          </div>
          <div className="shrink-0 border-t border-border bg-muted/30">
            <MongoIndexBuildNotice
              projectId={projectId}
              databaseId={databaseId}
              collection={collection}
              enabled={open}
              unique={unique && !uniqueUnsupported}
              partial={hasPartial}
            />
            {error ? (
              <p className="px-6 pt-3 text-[12px] text-destructive">{error}</p>
            ) : null}
            <div className="flex flex-col gap-2 px-6 py-4 sm:flex-row sm:justify-start">
              <Button type="submit" disabled={!input || createIndex.isPending}>
                {t('Create')}
              </Button>
              <Button
                type="button"
                variant="outline"
                onClick={() => onOpenChange(false)}
                disabled={createIndex.isPending}
              >
                {t('Cancel')}
              </Button>
            </div>
          </div>
        </form>
      </>
    </BaseDrawer>
  )
}

/**
 * How long the build may take, from the collection's size. MongoDB builds
 * indexes while reads and writes continue, and locks the collection
 * exclusively only at the start and end, so the notice is about duration and
 * load rather than blocking.
 */
function MongoIndexBuildNotice({
  projectId,
  databaseId,
  collection,
  enabled,
  unique,
  partial,
}: {
  projectId: string
  databaseId: string
  collection: string
  enabled: boolean
  unique: boolean
  partial: boolean
}) {
  const t = useT()
  const { collection: info } = useMongoCollection(
    enabled ? projectId : null,
    databaseId,
    collection,
  )
  const stats = useMongoCollectionStats(
    enabled ? projectId : null,
    databaseId,
    collection,
    info?.type,
  )
  const estimate = getNativeIndexBuildEstimate({
    estimatedRows: stats.data?.count,
    totalBytes: stats.data?.size,
    unique,
    hasCondition: partial,
  })
  if (!estimate) return null

  const Icon = estimate.severity === 'moderate' ? Clock : AlertCircle
  const statParts: string[] = []
  if (estimate.estimatedRows !== null) {
    statParts.push(
      `${t('Documents')}: ${Math.round(estimate.estimatedRows).toLocaleString(getIntlLocale())}`,
    )
  }
  if (estimate.totalBytes !== null) {
    statParts.push(
      `${t('Data size')}: ${formatBinaryBytes(estimate.totalBytes)}`,
    )
  }
  const factors: string[] = []
  if (partial) {
    factors.push(t('A partial index may reduce the amount of data scanned.'))
  }
  if (unique) {
    factors.push(
      t(
        'A unique index checks every document, which adds time on large collections.',
      ),
    )
  }

  return (
    <div
      role="status"
      className={cn(
        'border-b px-6 py-3',
        estimate.severity === 'major'
          ? 'border-amber-500/30 bg-amber-500/[0.08]'
          : estimate.severity === 'significant'
            ? 'border-amber-500/25 bg-amber-500/[0.06]'
            : 'border-amber-500/20 bg-amber-500/[0.04]',
      )}
    >
      <div className="flex gap-2.5">
        <Icon className="mt-0.5 h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" />
        <div className="min-w-0 space-y-1">
          <p className="text-[12px] font-medium text-amber-950 dark:text-amber-50">
            {t(BUILD_TITLES[estimate.severity])}
          </p>
          <p className="text-[11px] leading-relaxed text-amber-900/80 dark:text-amber-100/75">
            {t(
              'MongoDB builds the index while reads and writes continue, and locks the collection only briefly at the start and end. The build scans every document and adds load until it finishes.',
            )}
          </p>
          {statParts.length > 0 ? (
            <p className="text-[11px] text-amber-800/80 tabular-nums dark:text-amber-100/70">
              {statParts.join(' · ')}
            </p>
          ) : null}
          {factors.length > 0 ? (
            <p className="text-[11px] leading-relaxed text-amber-800/75 dark:text-amber-100/65">
              {factors.join(' · ')}
            </p>
          ) : null}
        </div>
      </div>
    </div>
  )
}

function OptionRow({
  id,
  label,
  description,
  checked,
  onCheckedChange,
  disabled,
  children,
}: {
  id: string
  label: string
  description: string
  checked: boolean
  onCheckedChange: (checked: boolean) => void
  disabled?: boolean
  children?: ReactNode
}) {
  return (
    <div className="px-4 py-3">
      <div className="flex items-center justify-between gap-4">
        <div className="min-w-0">
          <Label htmlFor={id} className="text-[13px] font-medium">
            {label}
          </Label>
          <p className="mt-0.5 text-[12px] text-muted-foreground">
            {description}
          </p>
        </div>
        <Switch
          id={id}
          checked={checked}
          onCheckedChange={onCheckedChange}
          disabled={disabled}
        />
      </div>
      {children}
    </div>
  )
}
