import { useState, type ReactNode } from 'react'
import { ChevronRight } from 'lucide-react'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  formatDate,
  getRelativeTimeString,
} from '@/components/global/shared/DateTooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import {
  BSON_TYPE_LABELS,
  bsonType,
  dateValue,
  formatShellScalar,
  isEJsonObject,
  numberValue,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'

/** Syntax colors shared with code blocks (`--code-*` in styles.css). */
export const MONGO_VALUE_CLASS = {
  key: 'text-foreground',
  string: 'text-[var(--code-string)]',
  number: 'text-[var(--code-function)]',
  keyword: 'text-[var(--code-keyword)]',
  constructor: 'text-[var(--code-module-keyword)]',
  muted: 'text-muted-foreground',
} as const

function isContainer(value: EJson | undefined): value is EJson[] | EJsonObject {
  if (Array.isArray(value)) return true
  return bsonType(value) === 'object'
}

function DateText({ value, text }: { value: EJson; text: string }) {
  const date = dateValue(value)
  if (!date)
    return <span className={MONGO_VALUE_CLASS.constructor}>{text}</span>
  return (
    <TooltipProvider delayDuration={300}>
      <Tooltip>
        <TooltipTrigger asChild>
          <span className={MONGO_VALUE_CLASS.number}>{date.toISOString()}</span>
        </TooltipTrigger>
        <TooltipContent side="top" className="text-xs">
          <div>{formatDate(date)}</div>
          <div className="text-muted-foreground">
            {getRelativeTimeString(date)}
          </div>
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  )
}

/** One scalar value, colored by type. Containers render as a short summary. */
export function MongoScalar({
  value,
  truncate,
}: {
  value: EJson | undefined
  truncate?: number
}) {
  const t = useT()
  const type = bsonType(value)
  if (value === undefined)
    return <span className={MONGO_VALUE_CLASS.muted}>-</span>
  if (Array.isArray(value)) {
    return (
      <span className={MONGO_VALUE_CLASS.muted}>
        {t('Array')} ({value.length.toLocaleString(getIntlLocale())})
      </span>
    )
  }
  switch (type) {
    case 'object':
      return (
        <span className={MONGO_VALUE_CLASS.muted}>
          {t('Object')} (
          {Object.keys(value as EJsonObject).length.toLocaleString(getIntlLocale())})
        </span>
      )
    case 'string': {
      const text = value as string
      if (truncate) {
        // One line in table cells: collapse line breaks and cut long text.
        const line = text.replace(/\s+/g, ' ')
        const shown =
          line.length > truncate ? `${line.slice(0, truncate)}…` : line
        return (
          <span className={cn(MONGO_VALUE_CLASS.string, 'whitespace-pre')}>
            "{shown}"
          </span>
        )
      }
      return (
        <span
          className={cn(
            MONGO_VALUE_CLASS.string,
            'whitespace-pre-wrap break-all',
          )}
        >
          "{text}"
        </span>
      )
    }
    case 'int':
    case 'long':
    case 'double':
    case 'decimal': {
      const number = numberValue(value)
      const text =
        type === 'decimal' || number === null
          ? (formatShellScalar(value) ?? '')
          : type === 'long'
            ? String(Object.values(value as EJsonObject)[0])
            : String(number)
      return <span className={MONGO_VALUE_CLASS.number}>{text}</span>
    }
    case 'bool':
      return <span className={MONGO_VALUE_CLASS.keyword}>{String(value)}</span>
    case 'null':
      return <span className={MONGO_VALUE_CLASS.keyword}>null</span>
    case 'date':
      return <DateText value={value} text={formatShellScalar(value) ?? ''} />
    case 'objectId': {
      const hex = (value as EJsonObject).$oid as string
      return (
        <span>
          <span className={MONGO_VALUE_CLASS.constructor}>ObjectId</span>
          <span className={MONGO_VALUE_CLASS.muted}>(</span>
          <span className={MONGO_VALUE_CLASS.string}>'{hex}'</span>
          <span className={MONGO_VALUE_CLASS.muted}>)</span>
        </span>
      )
    }
    default: {
      const text = formatShellScalar(value) ?? ''
      const shown =
        truncate && text.length > truncate
          ? `${text.slice(0, truncate)}…`
          : text
      return (
        <span
          className={cn(
            MONGO_VALUE_CLASS.constructor,
            truncate ? 'whitespace-pre' : 'break-all',
          )}
        >
          {shown}
        </span>
      )
    }
  }
}

/** The BSON type name of a value (`String`, `ObjectId`, …). */
export function MongoTypeLabel({
  value,
  className,
}: {
  value: EJson | undefined
  className?: string
}) {
  const t = useT()
  if (value === undefined) return null
  return (
    <span className={cn('text-[11px] text-muted-foreground', className)}>
      {t(BSON_TYPE_LABELS[bsonType(value)])}
    </span>
  )
}

type TreeRowProps = {
  name: ReactNode
  value: EJson
  depth: number
  defaultExpanded: boolean
  expandDepth: number
}

function TreeRow({
  name,
  value,
  depth,
  defaultExpanded,
  expandDepth,
}: TreeRowProps) {
  const container = isContainer(value)
  const [expanded, setExpanded] = useState(defaultExpanded)
  const empty =
    container &&
    (Array.isArray(value)
      ? value.length === 0
      : Object.keys(value).length === 0)
  const expandable = container && !empty
  const toggle = () => setExpanded((open) => !open)

  return (
    <div>
      {/* Not a <button>: the value can hold its own tooltip triggers. */}
      <div
        className={cn(
          'group/row flex min-w-0 items-start gap-1 rounded px-1 py-[1px] font-mono text-[13px] leading-5',
          expandable &&
            'cursor-pointer outline-none hover:bg-accent/40 focus-visible:ring-2 focus-visible:ring-ring/50',
        )}
        style={{ paddingInlineStart: depth * 16 + 4 }}
        role={expandable ? 'button' : undefined}
        tabIndex={expandable ? 0 : undefined}
        aria-expanded={expandable ? expanded : undefined}
        onClick={expandable ? toggle : undefined}
        onKeyDown={
          expandable
            ? (event) => {
                if (event.target !== event.currentTarget) return
                if (event.key === 'Enter' || event.key === ' ') {
                  event.preventDefault()
                  toggle()
                }
              }
            : undefined
        }
      >
        <span className="mt-[3px] flex h-3.5 w-3.5 shrink-0 items-center justify-center">
          {expandable ? (
            // The tree reads left to right in every language, so its
            // chevron is never mirrored.
            <ChevronRight
              className={cn(
                'icon-no-rtl-flip h-3 w-3 text-muted-foreground transition-transform',
                expanded && 'rotate-90',
              )}
            />
          ) : null}
        </span>
        <span className="shrink-0">
          <span className="text-foreground">{name}</span>
          <span className="text-muted-foreground">:</span>
        </span>
        <span className="ms-0.5 min-w-0 flex-1">
          <MongoScalar value={value} />
        </span>
      </div>
      {expandable && expanded ? (
        <MongoTreeChildren
          value={value}
          depth={depth + 1}
          expandDepth={expandDepth}
        />
      ) : null}
    </div>
  )
}

const FIELDS_SHOWN = 25

function MongoTreeChildren({
  value,
  depth,
  expandDepth,
}: {
  value: EJson[] | EJsonObject
  depth: number
  expandDepth: number
}) {
  const t = useT()
  const entries: [string, EJson][] = Array.isArray(value)
    ? value.map((item, index) => [String(index), item])
    : Object.entries(value)
  const [shown, setShown] = useState(FIELDS_SHOWN)
  const hidden = entries.length - shown
  return (
    <div>
      {entries.slice(0, shown).map(([key, item]) => (
        <TreeRow
          key={key}
          name={
            Array.isArray(value) ? (
              <span className="text-muted-foreground">{key}</span>
            ) : (
              key
            )
          }
          value={item}
          depth={depth}
          defaultExpanded={depth < expandDepth}
          expandDepth={expandDepth}
        />
      ))}
      {hidden > 0 ? (
        <button
          type="button"
          className="ms-1 mt-0.5 cursor-pointer rounded px-1 text-[12px] text-muted-foreground hover:text-foreground"
          style={{ marginInlineStart: depth * 16 + 24 }}
          onClick={() => setShown((count) => count + 100)}
        >
          {t('Show more fields')} ({hidden.toLocaleString(getIntlLocale())})
        </button>
      ) : null}
    </div>
  )
}

/**
 * A document as an expandable field tree, the way the list view shows it. It
 * reads left to right in every language, like code.
 */
export function MongoDocumentTree({
  document,
  expandDepth = 0,
  className,
}: {
  document: EJsonObject
  /** Nesting levels open by default. */
  expandDepth?: number
  className?: string
}) {
  if (!isEJsonObject(document)) return null
  return (
    <div dir="ltr" className={cn('min-w-0', className)}>
      <MongoTreeChildren value={document} depth={0} expandDepth={expandDepth} />
    </div>
  )
}

/** Any value: scalars inline, documents and arrays as a tree. */
export function MongoValueView({
  value,
  expandDepth = 1,
}: {
  value: EJson
  expandDepth?: number
}) {
  if (Array.isArray(value) || bsonType(value) === 'object') {
    return (
      <div dir="ltr" className="min-w-0">
        <MongoTreeChildren
          value={value as EJson[] | EJsonObject}
          depth={0}
          expandDepth={expandDepth}
        />
      </div>
    )
  }
  return (
    <div dir="ltr" className="font-mono text-[13px]">
      <MongoScalar value={value} />
    </div>
  )
}
