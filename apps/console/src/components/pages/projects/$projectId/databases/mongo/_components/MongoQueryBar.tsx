import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { ChevronDown, ChevronUp } from 'lucide-react'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { parseShellDocument } from '@/lib/mongo/ejson'
import {
  MONGO_MAX_TIME_MS_LIMIT,
  hasMongoQueryOptions,
  parseHint,
  type MongoDocumentsSearch,
  type MongoQueryField,
} from '@/lib/mongo/documents-search'
import { useT } from '@/lib/i18n/translate'
import { MongoQueryInput } from './MongoCodeEditor'

export type MongoQueryDraft = {
  filter: string
  project: string
  sort: string
  collation: string
  hint: string
  skip: string
  limit: string
  maxTimeMS: string
}

export function mongoQueryDraftFromSearch(
  search: MongoDocumentsSearch,
): MongoQueryDraft {
  return {
    filter: search.filter ?? '',
    project: search.project ?? '',
    sort: search.sort ?? '',
    collation: search.collation ?? '',
    hint: search.hint ?? '',
    skip: search.skip ? String(search.skip) : '',
    limit: search.limit ? String(search.limit) : '',
    maxTimeMS: search.maxTimeMS ? String(search.maxTimeMS) : '',
  }
}

function optionalInt(text: string): number | undefined {
  const trimmed = text.trim()
  if (!trimmed) return undefined
  const value = Number(trimmed)
  return Number.isInteger(value) && value >= 0 ? value : undefined
}

/** The URL fields for a draft; empty fields drop out of the URL. */
export function mongoQuerySearchFromDraft(
  draft: MongoQueryDraft,
): Partial<MongoDocumentsSearch> {
  const text = (value: string) => (value.trim() ? value.trim() : undefined)
  return {
    filter: text(draft.filter),
    project: text(draft.project),
    sort: text(draft.sort),
    collation: text(draft.collation),
    hint: text(draft.hint),
    skip: optionalInt(draft.skip) || undefined,
    limit: optionalInt(draft.limit) || undefined,
    maxTimeMS: optionalInt(draft.maxTimeMS) || undefined,
  }
}

function draftErrors(draft: MongoQueryDraft, t: (text: string) => string) {
  const errors: Partial<
    Record<MongoQueryField | 'skip' | 'limit' | 'maxTimeMS', string>
  > = {}
  for (const field of ['filter', 'project', 'sort', 'collation'] as const) {
    try {
      parseShellDocument(draft[field])
    } catch (error) {
      errors[field] = error instanceof Error ? error.message : String(error)
    }
  }
  try {
    parseHint(draft.hint)
  } catch (error) {
    errors.hint = error instanceof Error ? error.message : String(error)
  }
  for (const field of ['skip', 'limit', 'maxTimeMS'] as const) {
    const value = draft[field].trim()
    if (value && optionalInt(value) === undefined) {
      errors[field] = t('Use a whole number of 0 or more.')
    }
  }
  const maxTime = optionalInt(draft.maxTimeMS)
  if (maxTime !== undefined && maxTime > MONGO_MAX_TIME_MS_LIMIT) {
    errors.maxTimeMS = t('Use 60000 or less.')
  }
  return errors
}

function FieldLabel({
  children,
  htmlFor,
}: {
  children: ReactNode
  htmlFor?: string
}) {
  return (
    <label
      htmlFor={htmlFor}
      className="w-[4.75rem] shrink-0 pt-[7px] text-[12px] font-medium text-muted-foreground"
    >
      {children}
    </label>
  )
}

type MongoQueryBarProps = {
  search: MongoDocumentsSearch
  /** Field paths for completion. */
  fields: string[]
  isFetching: boolean
  onApply: (draft: MongoQueryDraft) => void
  onReset: () => void
  onExplain: (draft: MongoQueryDraft) => void
  explainDisabledReason?: string
  /** Extra controls at the end of the first row. */
  trailing?: ReactNode
}

/** Filter, projection, sort, collation, hint, skip, limit and time limit. */
export function MongoQueryBar({
  search,
  fields,
  isFetching,
  onApply,
  onReset,
  onExplain,
  explainDisabledReason,
  trailing,
}: MongoQueryBarProps) {
  const t = useT()
  const [draft, setDraft] = useState(() => mongoQueryDraftFromSearch(search))
  const [optionsOpen, setOptionsOpen] = useState(() =>
    hasMongoQueryOptions(search),
  )

  // Follow the URL when it changes outside the bar (history, links).
  const searchKey = JSON.stringify(mongoQueryDraftFromSearch(search))
  useEffect(() => {
    setDraft(JSON.parse(searchKey) as MongoQueryDraft)
  }, [searchKey])

  const errors = useMemo(() => draftErrors(draft, t), [draft, t])
  const invalid = Object.keys(errors).length > 0
  const dirty = JSON.stringify(draft) !== searchKey
  const applied = searchKey !== JSON.stringify(mongoQueryDraftFromSearch({}))
  const optionCount = [
    draft.project,
    draft.sort,
    draft.collation,
    draft.hint,
    draft.skip,
    draft.limit,
    draft.maxTimeMS,
  ].filter((value) => value.trim()).length

  const set = (field: keyof MongoQueryDraft) => (value: string) =>
    setDraft((current) => ({ ...current, [field]: value }))

  const apply = () => {
    if (invalid) return
    onApply(draft)
  }

  const documentInput = (
    field: 'project' | 'sort' | 'collation' | 'hint',
    label: string,
    placeholder: string,
  ) => (
    <div className="flex min-w-0 items-start gap-2">
      <FieldLabel>{label}</FieldLabel>
      <MongoQueryInput
        value={draft[field]}
        onChange={set(field)}
        onSubmit={apply}
        validate={
          field === 'hint'
            ? (text) => {
                if (text.trim().startsWith('{')) parseShellDocument(text)
              }
            : (text) => {
                parseShellDocument(text)
              }
        }
        fields={fields}
        placeholder={placeholder}
        ariaLabel={label}
        className="min-w-0 flex-1"
      />
    </div>
  )

  const numberInput = (
    field: 'skip' | 'limit' | 'maxTimeMS',
    label: string,
    placeholder: string,
    suffix?: string,
  ) => (
    <div className="flex min-w-0 items-start gap-2">
      <FieldLabel htmlFor={`mongo-query-${field}`}>{label}</FieldLabel>
      <div className="relative min-w-0 flex-1">
        {suffix ? (
          <span className="pointer-events-none absolute end-3 top-[7px] text-[12px] text-muted-foreground">
            {suffix}
          </span>
        ) : null}
        <Input
          id={`mongo-query-${field}`}
          value={draft[field]}
          onChange={(event) => set(field)(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault()
              apply()
            }
          }}
          inputMode="numeric"
          placeholder={placeholder}
          aria-invalid={Boolean(errors[field])}
          className={cn(
            'h-8 font-mono text-[13px]',
            suffix && 'pe-9',
            errors[field] && 'border-destructive',
          )}
        />
        {errors[field] ? (
          <p className="mt-1 text-[11px] text-destructive">{errors[field]}</p>
        ) : null}
      </div>
    </div>
  )

  return (
    <div className="shrink-0 border-b border-border bg-background px-4 py-3 sm:px-6">
      <div className="flex min-w-0 flex-col gap-2 lg:flex-row lg:items-start">
        <div className="flex min-w-0 flex-1 items-start gap-2">
          <FieldLabel>{t('Filter')}</FieldLabel>
          <MongoQueryInput
            value={draft.filter}
            onChange={set('filter')}
            onSubmit={apply}
            validate={(text) => {
              parseShellDocument(text)
            }}
            fields={fields}
            placeholder="{ field: 'value' }"
            ariaLabel={t('Filter')}
            className="min-w-0 flex-1"
          />
        </div>
        <div className="flex shrink-0 flex-wrap items-center gap-2 ps-[5.25rem] lg:ps-0">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-8 gap-1 px-2 text-[13px]"
            onClick={() => setOptionsOpen((open) => !open)}
            aria-expanded={optionsOpen}
          >
            {t('Options')}
            {optionCount > 0 ? (
              <span className="ms-0.5 rounded bg-muted px-1.5 text-[11px] text-muted-foreground tabular-nums">
                {optionCount}
              </span>
            ) : null}
            {optionsOpen ? (
              <ChevronUp className="h-3.5 w-3.5" />
            ) : (
              <ChevronDown className="h-3.5 w-3.5" />
            )}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 text-[13px]"
            onClick={() => {
              setDraft(mongoQueryDraftFromSearch({}))
              onReset()
            }}
            disabled={!applied && !dirty}
          >
            {t('Reset')}
          </Button>
          <TooltipProvider delayDuration={0}>
            <Tooltip>
              <TooltipTrigger asChild>
                <span className="inline-flex">
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-8 text-[13px]"
                    onClick={() => onExplain(draft)}
                    disabled={invalid || Boolean(explainDisabledReason)}
                  >
                    {t('Explain')}
                  </Button>
                </span>
              </TooltipTrigger>
              <TooltipContent side="bottom" className="max-w-xs text-xs">
                {explainDisabledReason ??
                  t(
                    'Show how MongoDB runs this query and which index it uses.',
                  )}
              </TooltipContent>
            </Tooltip>
          </TooltipProvider>
          <Button
            type="button"
            size="sm"
            className="h-8 min-w-16 text-[13px]"
            onClick={apply}
            disabled={invalid || isFetching}
          >
            {t('Find')}
          </Button>
          {trailing}
        </div>
      </div>
      {optionsOpen ? (
        <div className="mt-2 grid min-w-0 gap-2 lg:grid-cols-2">
          {documentInput('project', t('Projection'), '{ field: 0 }')}
          {documentInput('sort', t('Sort'), '{ field: -1 }')}
          {documentInput('collation', t('Collation'), "{ locale: 'simple' }")}
          {documentInput('hint', t('Hint'), t("{ field: -1 } or 'index_name'"))}
          <div className="grid min-w-0 gap-2 sm:grid-cols-3 lg:col-span-2">
            {numberInput('skip', t('Skip'), '0')}
            {numberInput('limit', t('Limit'), '0')}
            {numberInput(
              'maxTimeMS',
              t('Max time'),
              String(MONGO_MAX_TIME_MS_LIMIT),
              'ms',
            )}
          </div>
        </div>
      ) : null}
    </div>
  )
}
