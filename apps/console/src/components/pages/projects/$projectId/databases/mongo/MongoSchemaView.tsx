import { useCallback, useMemo, useState } from 'react'
import { useNavigate } from '@tanstack/react-router'
import { ChevronRight, Download, ShieldCheck } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { downloadAsFile } from '@/lib/utils/database-schema-export'
import { mongoNav } from '@/lib/mongo-database-routes'
import { useMongoCollection, useMongoSchema } from '@/lib/react-query/hooks'
import {
  BSON_TYPE_LABELS,
  parseShellDocument,
  toRelaxed,
  type BsonType,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import {
  MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE,
  MONGO_SCHEMA_SAMPLE_SIZES,
  schemaPaths,
  type MongoSchemaField,
  type MongoSchemaTypeStats,
} from '@/lib/mongo/schema'
import { useMongoCollectionHeaderSlot } from './_components/MongoCollectionHeaderSlotContext'
import { MongoQueryInput } from './_components/MongoCodeEditor'

/** One quiet color per type family, so the bars read at a glance. */
const TYPE_COLORS: Partial<Record<BsonType, string>> = {
  string: 'bg-emerald-500/70',
  int: 'bg-sky-500/70',
  long: 'bg-sky-600/70',
  double: 'bg-sky-400/70',
  decimal: 'bg-cyan-500/70',
  bool: 'bg-amber-500/70',
  date: 'bg-violet-500/70',
  objectId: 'bg-fuchsia-500/60',
  object: 'bg-slate-500/60',
  array: 'bg-orange-500/60',
  null: 'bg-zinc-400/70',
}

function typeColor(type: BsonType): string {
  return TYPE_COLORS[type] ?? 'bg-rose-400/60'
}

function percent(value: number): string {
  if (value >= 0.995) return '100%'
  if (value > 0 && value < 0.01) return '<1%'
  return `${Math.round(value * 100)}%`
}

function formatRange(
  stats: MongoSchemaTypeStats,
  t: (text: string) => string,
): string | null {
  if (stats.min === null || stats.max === null) return null
  // An ObjectId starts with its creation time, so its range reads as dates.
  if (stats.type === 'date' || stats.type === 'objectId') {
    const from = new Date(stats.min).toISOString().slice(0, 10)
    const to = new Date(stats.max).toISOString().slice(0, 10)
    return from === to ? from : `${from} → ${to}`
  }
  const format = (value: number) =>
    value.toLocaleString(getIntlLocale(), { maximumFractionDigits: 2 })
  const range =
    stats.min === stats.max
      ? format(stats.min)
      : `${format(stats.min)} → ${format(stats.max)}`
  return stats.mean === null
    ? range
    : `${range} · ${t('{value} average').replace('{value}', format(stats.mean))}`
}

function TypeBar({ types }: { types: MongoSchemaTypeStats[] }) {
  return (
    <div className="flex h-2 w-full overflow-hidden rounded-full bg-muted">
      {types.map((stats) => (
        <div
          key={stats.type}
          className={typeColor(stats.type)}
          style={{ width: `${Math.max(stats.probability * 100, 1.5)}%` }}
        />
      ))}
    </div>
  )
}

function TypeDetails({ stats }: { stats: MongoSchemaTypeStats }) {
  const t = useT()
  const range = formatRange(stats, t)
  return (
    <div className="space-y-1.5">
      <div className="flex items-center gap-2 text-[12px]">
        <span
          className={cn('h-2 w-2 shrink-0 rounded-full', typeColor(stats.type))}
        />
        <span className="font-medium">
          {t(BSON_TYPE_LABELS[stats.type] ?? stats.type)}
        </span>
        <span className="text-muted-foreground tabular-nums">
          {percent(stats.probability)}
        </span>
        {stats.type !== 'object' &&
        stats.type !== 'array' &&
        stats.distinct > 0 ? (
          <span className="text-muted-foreground tabular-nums">
            · {stats.distinct.toLocaleString(getIntlLocale())}
            {stats.distinctCapped ? '+' : ''}{' '}
            {stats.distinct === 1 ? t('distinct value') : t('distinct values')}
          </span>
        ) : null}
        {stats.lengths ? (
          <span className="text-muted-foreground tabular-nums">
            ·{' '}
            {stats.lengths.min === stats.lengths.max ? (
              `${stats.lengths.min.toLocaleString(getIntlLocale())} ${t('items')}`
            ) : (
              <>
                <bdi dir="ltr">
                  {stats.lengths.min.toLocaleString(getIntlLocale())} →{' '}
                  {stats.lengths.max.toLocaleString(getIntlLocale())}
                </bdi>{' '}
                {t('items')}
              </>
            )}
          </span>
        ) : null}
      </div>
      {range ? (
        <p className="ps-4 font-mono text-[11px] text-muted-foreground">
          <bdi dir="ltr">{range}</bdi>
        </p>
      ) : null}
      {stats.values.length > 0 && stats.type !== 'objectId' ? (
        <div className="flex flex-wrap gap-1 ps-4">
          {stats.values.slice(0, 8).map((value) => (
            <code
              key={value.label}
              className="max-w-60 truncate rounded bg-muted px-1.5 py-0.5 font-mono text-[11px]"
              title={value.label}
            >
              {value.label}
              {value.count > 1 ? (
                <span className="ms-1 text-muted-foreground">
                  ×{value.count.toLocaleString(getIntlLocale())}
                </span>
              ) : null}
            </code>
          ))}
        </div>
      ) : null}
    </div>
  )
}

function FieldRow({
  field,
  depth,
}: {
  field: MongoSchemaField
  depth: number
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const nested = field.fields.length > 0
  return (
    <>
      <div
        className={cn(
          'grid gap-4 border-b border-border px-4 py-3 last:border-b-0 md:grid-cols-[minmax(12rem,18rem)_1fr]',
        )}
      >
        <div
          className="flex min-w-0 items-start gap-1.5"
          style={{ paddingInlineStart: depth * 16 }}
        >
          {nested ? (
            <button
              type="button"
              onClick={() => setOpen((value) => !value)}
              aria-expanded={open}
              aria-label={open ? t('Collapse') : t('Expand')}
              className="mt-0.5 flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded text-muted-foreground hover:text-foreground"
            >
              <ChevronRight
                className={cn(
                  'h-3.5 w-3.5 transition-transform',
                  open && 'rotate-90 rtl:-rotate-90',
                )}
              />
            </button>
          ) : (
            <span className="h-4 w-4 shrink-0" />
          )}
          <div className="min-w-0">
            <p
              className="truncate font-mono text-[13px] font-medium"
              title={field.path}
            >
              <bdi dir="ltr">{field.name}</bdi>
            </p>
            <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
              {t('{percent} of documents').replace(
                '{percent}',
                percent(field.probability),
              )}
            </p>
          </div>
        </div>
        <div className="min-w-0 space-y-2.5">
          <TypeBar types={field.types} />
          <div className="grid gap-2 lg:grid-cols-2">
            {field.types.map((stats) => (
              <TypeDetails key={stats.type} stats={stats} />
            ))}
          </div>
          {field.arrayTypes.length > 0 ? (
            <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
              {t('Array items')}:
              {field.arrayTypes.map((stats) => (
                <Badge
                  key={stats.type}
                  variant="outline"
                  className="text-[10px] font-medium"
                >
                  {t(BSON_TYPE_LABELS[stats.type] ?? stats.type)}{' '}
                  {percent(stats.probability)}
                </Badge>
              ))}
            </div>
          ) : null}
        </div>
      </div>
      {open
        ? field.fields.map((child) => (
            <FieldRow key={child.path} field={child} depth={depth + 1} />
          ))
        : null}
    </>
  )
}

export function MongoSchemaView({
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
  const { collection: info } = useMongoCollection(
    projectId,
    databaseId,
    collection,
  )
  const [size, setSize] = useState<number>(MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE)
  const [filterText, setFilterText] = useState('')
  const [filter, setFilter] = useState<EJsonObject>({})
  const [run, setRun] = useState(0)
  const schema = useMongoSchema(
    projectId,
    databaseId,
    collection,
    size,
    filter,
    run,
  )
  const fields = useMemo(
    () => (schema.data ? schemaPaths(schema.data) : []),
    [schema.data],
  )

  const filterError = useMemo(() => {
    if (!filterText.trim()) return null
    try {
      parseShellDocument(filterText)
      return null
    } catch (error) {
      return getErrorMessage(error)
    }
  }, [filterText])

  const analyze = useCallback(() => {
    if (filterError) return
    setFilter(filterText.trim() ? parseShellDocument(filterText) : {})
    setRun((value) => value + 1)
  }, [filterError, filterText])

  const { isFetching } = schema
  // Analyze is the refresh here, so the header row stays empty.
  useMongoCollectionHeaderSlot({})

  const exportSchema = () => {
    if (!schema.data) return
    downloadAsFile(
      JSON.stringify(toRelaxed(schema.data as unknown as EJsonObject), null, 2),
      `${collection}-schema.json`,
      'application/json',
    )
  }

  const generateRules = () =>
    void navigate({
      ...mongoNav({ projectId, databaseId })
        .collection({ collectionId: collection })
        .validation(),
      search: { generate: 'true' },
    })

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-border px-4 py-3 sm:px-6">
        <span className="text-[13px] font-medium text-muted-foreground">
          {t('Filter')}
        </span>
        <div className="min-w-64 flex-1">
          <MongoQueryInput
            value={filterText}
            onChange={setFilterText}
            onSubmit={analyze}
            validate={(text) => {
              if (text.trim()) parseShellDocument(text)
            }}
            fields={fields}
            placeholder="{ field: 'value' }"
            ariaLabel={t('Filter')}
          />
        </div>
        <Select
          value={String(size)}
          onValueChange={(value) => setSize(Number(value))}
        >
          <SelectTrigger
            className="h-8 w-52 text-[13px]"
            aria-label={t('Sample size')}
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {MONGO_SCHEMA_SAMPLE_SIZES.map((item) => (
              <SelectItem
                key={item}
                value={String(item)}
                className="text-[13px]"
              >
                {t('Sample {count} documents').replace(
                  '{count}',
                  item.toLocaleString(getIntlLocale()),
                )}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Button
          size="sm"
          className="h-8 text-[13px]"
          onClick={analyze}
          disabled={Boolean(filterError) || isFetching}
        >
          {t('Analyze schema')}
        </Button>
        <div className="ms-auto flex items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            className="h-8 gap-1.5 text-[13px]"
            onClick={exportSchema}
            disabled={!schema.data}
          >
            <Download className="h-3.5 w-3.5" />
            {t('Export')}
          </Button>
          {/* MongoDB rejects validators on views and time series collections. */}
          {info && info.type === 'collection' ? (
            <Button
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 text-[13px]"
              onClick={generateRules}
            >
              <ShieldCheck className="h-3.5 w-3.5" />
              {t('Generate validation rules')}
            </Button>
          ) : null}
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-4 sm:px-6">
        {filterError ? (
          <p className="mb-3 text-[12px] text-destructive">{filterError}</p>
        ) : null}
        {schema.error ? (
          <div className="rounded-lg border border-destructive/30 bg-destructive/5 px-4 py-3 text-[13px] text-destructive">
            {getErrorMessage(schema.error)}
          </div>
        ) : !schema.data ? (
          <p className="py-16 text-center text-[13px] text-muted-foreground">
            {t('Sampling documents…')}
          </p>
        ) : schema.data.sampled === 0 ? (
          <div className="flex flex-col items-center justify-center px-6 py-16 text-center">
            <p className="text-[15px] font-medium">
              {t('No documents to analyze')}
            </p>
            <p className="mt-2 max-w-sm text-[13px] text-muted-foreground">
              {t(
                'Insert documents, or change the filter, to see the shape of this collection.',
              )}
            </p>
          </div>
        ) : (
          <div
            className={cn(
              'space-y-3 transition-opacity',
              isFetching && 'opacity-60',
            )}
          >
            <p className="text-[12px] text-muted-foreground tabular-nums">
              {t('Analyzed {count} sampled documents').replace(
                '{count}',
                schema.data.sampled.toLocaleString(getIntlLocale()),
              )}{' '}
              ·{' '}
              {t('{count} top-level fields').replace(
                '{count}',
                schema.data.fields.length.toLocaleString(getIntlLocale()),
              )}
            </p>
            <div className="overflow-hidden rounded-lg border border-border bg-card/50">
              {schema.data.fields.map((field) => (
                <FieldRow key={field.path} field={field} depth={0} />
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  )
}
