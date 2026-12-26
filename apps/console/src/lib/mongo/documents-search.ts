import {
  parseShell,
  parseShellDocument,
  isBsonWrapper,
  isEJsonObject,
  type EJsonObject,
} from './ejson'
import { type MongoFindQuery } from './commands'
import {
  MONGO_DEFAULT_PAGE_SIZE,
  type MongoDocumentsSearch,
} from './documents-search-schema'

export {
  MONGO_DOCUMENT_VIEWS,
  MONGO_MAX_TIME_MS_LIMIT,
  type MongoDocumentView,
  type MongoDocumentsSearch,
} from './documents-search-schema'

export type MongoQueryField =
  | 'filter'
  | 'project'
  | 'sort'
  | 'collation'
  | 'hint'

export const MONGO_QUERY_FIELDS: MongoQueryField[] = [
  'filter',
  'project',
  'sort',
  'collation',
  'hint',
]

/** A hint is an index name or a key pattern. */
export function parseHint(text: string): EJsonObject | string | undefined {
  const trimmed = text.trim()
  if (!trimmed) return undefined
  if (trimmed.startsWith('{')) return parseShellDocument(trimmed)
  const value = parseShell(
    trimmed.startsWith("'") || trimmed.startsWith('"')
      ? trimmed
      : JSON.stringify(trimmed),
  )
  if (typeof value === 'string') return value
  if (isEJsonObject(value) && !isBsonWrapper(value)) return value
  throw new Error(
    'A hint is an index name or a key pattern such as { field: 1 }.',
  )
}

export type MongoDocumentsRequest = {
  /** The page's find. */
  query: MongoFindQuery
  countFilter: EJsonObject
  countOptions: { collation?: EJsonObject; hint?: EJsonObject | string }
  page: number
  pageSize: number
  /** The query's own skip and limit, before paging. */
  skip: number
  limit?: number
  /** The page starts past the query's limit, so nothing is read. */
  outOfRange: boolean
  /** Fields that did not parse; the request falls back to `{}` for each. */
  errors: Partial<Record<MongoQueryField, string>>
}

function parseField(
  text: string | undefined,
  field: MongoQueryField,
  errors: MongoDocumentsRequest['errors'],
): EJsonObject | undefined {
  if (!text?.trim()) return undefined
  try {
    return parseShellDocument(text)
  } catch (error) {
    errors[field] = error instanceof Error ? error.message : String(error)
    return undefined
  }
}

/** The find and count that the documents tab runs for a URL. */
export function mongoDocumentsRequest(
  search: MongoDocumentsSearch,
): MongoDocumentsRequest {
  const errors: MongoDocumentsRequest['errors'] = {}
  const filter = parseField(search.filter, 'filter', errors) ?? {}
  const projection = parseField(search.project, 'project', errors)
  const sort = parseField(search.sort, 'sort', errors)
  const collation = parseField(search.collation, 'collation', errors)
  let hint: EJsonObject | string | undefined
  try {
    hint = search.hint ? parseHint(search.hint) : undefined
  } catch (error) {
    errors.hint = error instanceof Error ? error.message : String(error)
  }

  const pageSize = search.pageSize ?? MONGO_DEFAULT_PAGE_SIZE
  const page = search.page ?? 1
  const skip = search.skip ?? 0
  // A limit of 0 means no limit, as in mongosh.
  const limit = search.limit ? search.limit : undefined
  const offset = (page - 1) * pageSize
  const remaining =
    limit === undefined ? pageSize : Math.min(pageSize, limit - offset)

  return {
    query: {
      filter,
      projection,
      sort,
      collation,
      hint,
      skip: skip + offset || undefined,
      limit: Math.max(1, remaining),
      maxTimeMS: search.maxTimeMS,
    },
    countFilter: filter,
    countOptions: { collation, hint },
    page,
    pageSize,
    skip,
    limit,
    outOfRange: remaining <= 0,
    errors,
  }
}

/** How many documents the query returns, from the collection count. */
export function mongoQueryTotal(
  count: number | null | undefined,
  request: Pick<MongoDocumentsRequest, 'skip' | 'limit'>,
): number | null {
  if (count === null || count === undefined) return null
  const afterSkip = Math.max(0, count - request.skip)
  return request.limit === undefined
    ? afterSkip
    : Math.min(afterSkip, request.limit)
}

/** True when any query option besides the filter is set. */
export function hasMongoQueryOptions(search: MongoDocumentsSearch): boolean {
  return Boolean(
    search.project?.trim() ||
      search.sort?.trim() ||
      search.collation?.trim() ||
      search.hint?.trim() ||
      search.skip ||
      search.limit ||
      search.maxTimeMS,
  )
}
