/**
 * What the runtime logs viewer shows: which resource, stream, levels and time
 * window, and the search text. Pages that own a URL keep these in their search
 * params, so a filtered view survives a reload and can be shared as a link.
 */

import { z } from 'zod'
import type { RuntimeLogEntry } from '@/lib/runtime-log-entry'
import {
  RUNTIME_LOG_LEVELS,
  type RuntimeLogLevel,
} from '@/lib/runtime-log-line'
import type {
  RuntimeLogRange,
  RuntimeLogResourceType,
  RuntimeLogScope,
  RuntimeLogsFilter,
  RuntimeLogStream,
  RuntimeLogWindow,
} from '@/lib/react-query/hooks/runtime-logs'

const RESOURCE_TYPES: readonly RuntimeLogResourceType[] = [
  'functions',
  'sites',
  'databases',
]

/** Every resource (`type` null), every resource of one type, or one resource. */
export interface RuntimeLogResource {
  type: RuntimeLogResourceType | null
  id?: string
  /** Shown on the picker once a search no longer lists the picked resource. */
  name?: string
}

export interface RuntimeLogFilters {
  /** Project-wide lists only. Sent to the API. */
  resource: RuntimeLogResource
  /** Sent to the API. */
  stream: RuntimeLogStream
  /** Levels to show; empty shows every level. Filters the loaded lines. */
  levels: RuntimeLogLevel[]
  /** Look-back window, resolved against the clock on every fetch. */
  range: RuntimeLogRange
  /** A window picked on the volume chart; replaces `range` while set. */
  window?: RuntimeLogWindow
  /** Matched against the loaded lines. */
  search: string
}

export const DEFAULT_RUNTIME_LOG_FILTERS: RuntimeLogFilters = {
  resource: { type: null },
  stream: 'all',
  levels: [],
  range: '1h',
  search: '',
}

/** Search params of pages that keep the viewer's filters in their URL. */
export const runtimeLogsSearchSchema = z.object({
  /** `functions`, `functions:<functionId>`, `sites:<siteId>`, `databases`... */
  resource: z.string().optional().catch(undefined),
  stream: z.enum(['stdout', 'stderr']).optional().catch(undefined),
  /** Comma-separated levels: `error,warn`. */
  level: z.string().optional().catch(undefined),
  range: z.enum(['15m', '1h', '6h', '24h']).optional().catch(undefined),
  /** A chart window, as ISO timestamps. */
  from: z.string().optional().catch(undefined),
  to: z.string().optional().catch(undefined),
  q: z.string().optional().catch(undefined),
})

export type RuntimeLogsSearch = z.infer<typeof runtimeLogsSearchSchema>

function parseResource(value: string | undefined): RuntimeLogResource {
  if (!value) return { type: null }
  const colon = value.indexOf(':')
  const type = (colon === -1 ? value : value.slice(0, colon)) as
    | RuntimeLogResourceType
    | string
  if (!RESOURCE_TYPES.includes(type as RuntimeLogResourceType)) {
    return { type: null }
  }
  const id = colon === -1 ? '' : value.slice(colon + 1)
  return id
    ? { type: type as RuntimeLogResourceType, id }
    : { type: type as RuntimeLogResourceType }
}

/** Every level, or none, is the same as no level filter. */
export function normalizeRuntimeLogLevels(
  levels: Iterable<string>,
): RuntimeLogLevel[] {
  const picked = RUNTIME_LOG_LEVELS.filter((level) =>
    new Set(levels).has(level),
  )
  return picked.length === RUNTIME_LOG_LEVELS.length ? [] : picked
}

function parseWindow(
  from: string | undefined,
  to: string | undefined,
): RuntimeLogWindow | undefined {
  if (!from || !to) return undefined
  const start = Date.parse(from)
  const end = Date.parse(to)
  if (!Number.isFinite(start) || !Number.isFinite(end) || start >= end) {
    return undefined
  }
  return {
    from: new Date(start).toISOString(),
    to: new Date(end).toISOString(),
  }
}

export function runtimeLogFiltersFromSearch(
  search: RuntimeLogsSearch,
): RuntimeLogFilters {
  return {
    resource: parseResource(search.resource),
    stream: search.stream ?? 'all',
    levels: normalizeRuntimeLogLevels((search.level ?? '').split(',')),
    range: search.range ?? DEFAULT_RUNTIME_LOG_FILTERS.range,
    window: parseWindow(search.from, search.to),
    search: search.q ?? '',
  }
}

/**
 * The search params for `filters`. Defaults come back `undefined`, so
 * spreading the result over the current params clears them from the URL.
 */
export function runtimeLogsSearchFromFilters(
  filters: RuntimeLogFilters,
): RuntimeLogsSearch {
  const { resource } = filters
  return {
    resource: resource.type
      ? resource.id
        ? `${resource.type}:${resource.id}`
        : resource.type
      : undefined,
    stream: filters.stream === 'all' ? undefined : filters.stream,
    level: filters.levels.length > 0 ? filters.levels.join(',') : undefined,
    range:
      filters.range === DEFAULT_RUNTIME_LOG_FILTERS.range
        ? undefined
        : filters.range,
    from: filters.window?.from,
    to: filters.window?.to,
    q: filters.search.trim() || undefined,
  }
}

/**
 * What `filters` ask the API for. Route loaders and the view build it the
 * same way, so a loader's prefetch is the query the view reads.
 */
export function runtimeLogsFilter(
  resourceType: RuntimeLogScope,
  filters: RuntimeLogFilters,
  deploymentId?: string,
): RuntimeLogsFilter {
  const isProject = resourceType === null
  return {
    deploymentId,
    resourceType: isProject ? (filters.resource.type ?? undefined) : undefined,
    resourceId: isProject ? filters.resource.id : undefined,
    stream: filters.stream,
    range: filters.range,
    window: filters.window,
  }
}

/** Nothing narrowed and the default range: the view as it first opens. */
export function isDefaultRuntimeLogFilters(
  filters: RuntimeLogFilters,
): boolean {
  return (
    filters.resource.type === null &&
    filters.stream === 'all' &&
    filters.levels.length === 0 &&
    filters.search.trim() === '' &&
    filters.window === undefined &&
    filters.range === DEFAULT_RUNTIME_LOG_FILTERS.range
  )
}

/** True when any filter narrows the loaded lines in the browser. */
export function filtersLoadedLines(filters: RuntimeLogFilters): boolean {
  return filters.levels.length > 0 || filters.search.trim() !== ''
}

/** A filter a line's context menu offers from the line's own values. */
export interface RuntimeLogQuickFilter {
  field: 'level' | 'resource' | 'resourceType' | 'stream'
  /** The list already shows only this value, so choosing it clears the filter. */
  active: boolean
  /** The filters it sets. */
  patch: Partial<RuntimeLogFilters>
  /** The filters that hide lines with this value instead, where they can. */
  exclude?: Partial<RuntimeLogFilters>
}

/**
 * The quick filters a line's context menu offers, in the row's order: its
 * level, its resource and kind of resource on project-wide lists, then its
 * stream. Each shows only lines like this one, or clears itself once in use.
 * Level and stream can hide those lines instead; a resource can't, since the
 * API reads one resource or one kind, never all but one.
 */
export function runtimeLogQuickFilters(
  entry: Pick<RuntimeLogEntry, 'log' | 'level'>,
  filters: RuntimeLogFilters,
  /**
   * Project-wide lists only. `filterable` when the list can narrow to the
   * line's resource, and `name` for the picker to show once it does.
   */
  resource?: { filterable: boolean; name?: string },
): RuntimeLogQuickFilter[] {
  const { log, level } = entry
  const quick: RuntimeLogQuickFilter[] = []

  const onlyLevel = filters.levels.length === 1 && filters.levels[0] === level
  const shownLevels: readonly RuntimeLogLevel[] =
    filters.levels.length > 0 ? filters.levels : RUNTIME_LOG_LEVELS
  quick.push({
    field: 'level',
    active: onlyLevel,
    patch: { levels: onlyLevel ? [] : [level] },
    exclude:
      onlyLevel || !shownLevels.includes(level)
        ? undefined
        : {
            levels: normalizeRuntimeLogLevels(
              shownLevels.filter((shown) => shown !== level),
            ),
          },
  })

  const type = RESOURCE_TYPES.find((known) => known === log.resourceType)
  if (resource && filters.resource.id) {
    // Every line is the picked resource's, so the filter only clears
    quick.push({
      field: 'resource',
      active: true,
      patch: { resource: { type: null } },
    })
  } else if (resource && type) {
    if (resource.filterable) {
      quick.push({
        field: 'resource',
        active: false,
        patch: { resource: { type, id: log.resourceId, name: resource.name } },
      })
    }
    const kind = filters.resource.type === type
    quick.push({
      field: 'resourceType',
      active: kind,
      patch: { resource: kind ? { type: null } : { type } },
    })
  }

  if (log.stream === 'stdout' || log.stream === 'stderr') {
    const onlyStream = filters.stream === log.stream
    quick.push({
      field: 'stream',
      active: onlyStream,
      patch: { stream: onlyStream ? 'all' : log.stream },
      exclude:
        filters.stream === 'all'
          ? { stream: log.stream === 'stdout' ? 'stderr' : 'stdout' }
          : undefined,
    })
  }

  return quick
}
