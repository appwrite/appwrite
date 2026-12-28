import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import {
  DEFAULT_RUNTIME_LOG_FILTERS,
  normalizeRuntimeLogLevels,
  runtimeLogFiltersFromSearch,
  runtimeLogQuickFilters,
  runtimeLogsSearchFromFilters,
  runtimeLogsSearchSchema,
  type RuntimeLogFilters,
  type RuntimeLogQuickFilter,
} from '@/lib/runtime-log-filters'
import type { RuntimeLogLevel } from '@/lib/runtime-log-line'

describe('runtime log filters', () => {
  test('read the defaults from an empty URL', () => {
    expect(runtimeLogFiltersFromSearch({})).toEqual({
      ...DEFAULT_RUNTIME_LOG_FILTERS,
      window: undefined,
    })
  })

  test('round-trip through search params', () => {
    const filters = {
      resource: { type: 'functions' as const, id: 'checkout' },
      stream: 'stderr' as const,
      levels: normalizeRuntimeLogLevels(['error', 'warn']),
      range: '6h' as const,
      window: {
        from: '2026-11-27T10:00:00.000Z',
        to: '2026-11-27T10:15:00.000Z',
      },
      search: 'timeout',
    }
    const search = runtimeLogsSearchFromFilters(filters)
    expect(search).toEqual({
      resource: 'functions:checkout',
      stream: 'stderr',
      level: 'warn,error',
      range: '6h',
      from: '2026-11-27T10:00:00.000Z',
      to: '2026-11-27T10:15:00.000Z',
      q: 'timeout',
    })
    expect(runtimeLogFiltersFromSearch(search)).toEqual(filters)
  })

  test('leave defaults out of the URL', () => {
    expect(runtimeLogsSearchFromFilters(DEFAULT_RUNTIME_LOG_FILTERS)).toEqual({
      resource: undefined,
      stream: undefined,
      level: undefined,
      range: undefined,
      from: undefined,
      to: undefined,
      q: undefined,
    })
  })

  test('ignore values the viewer does not know', () => {
    const search = runtimeLogsSearchSchema.parse({
      resource: 'buckets:photos',
      stream: 'stdin',
      level: 'fatal,error',
      range: '7d',
      from: 'yesterday',
      to: '2026-11-27T10:00:00.000Z',
    })
    const filters = runtimeLogFiltersFromSearch(search)
    expect(filters.resource).toEqual({ type: null })
    expect(filters.stream).toBe('all')
    expect(filters.levels).toEqual(['error'])
    expect(filters.range).toBe('1h')
    expect(filters.window).toBeUndefined()
  })

  test('treat every level as no level filter', () => {
    expect(
      normalizeRuntimeLogLevels(['debug', 'info', 'warn', 'error']),
    ).toEqual([])
  })

  test('read a whole kind of resource', () => {
    expect(
      runtimeLogFiltersFromSearch({ resource: 'databases' }).resource,
    ).toEqual({ type: 'databases' })
  })
})

/** A line from `checkout`, a function, on the given stream and level. */
function line(
  level: RuntimeLogLevel,
  fields: Partial<Models.RuntimeLog> = {},
): { log: Models.RuntimeLog; level: RuntimeLogLevel } {
  return {
    level,
    log: {
      $id: 'log1',
      resourceType: 'functions',
      resourceId: 'checkout',
      resourceInternalId: '1',
      deploymentId: 'dep1',
      region: 'fra',
      timestamp: '2026-11-29T10:00:00.000Z',
      stream: 'stderr',
      message: 'payment failed',
      ...fields,
    },
  }
}

function filtered(patch: Partial<RuntimeLogFilters>): RuntimeLogFilters {
  return { ...DEFAULT_RUNTIME_LOG_FILTERS, ...patch }
}

function byField(
  filters: RuntimeLogQuickFilter[],
): Partial<Record<RuntimeLogQuickFilter['field'], RuntimeLogQuickFilter>> {
  return Object.fromEntries(filters.map((filter) => [filter.field, filter]))
}

describe('runtime log quick filters', () => {
  test('a line offers its level and stream, to show only or to hide', () => {
    expect(
      runtimeLogQuickFilters(line('error'), DEFAULT_RUNTIME_LOG_FILTERS),
    ).toEqual([
      {
        field: 'level',
        active: false,
        patch: { levels: ['error'] },
        exclude: { levels: ['debug', 'info', 'warn'] },
      },
      {
        field: 'stream',
        active: false,
        patch: { stream: 'stderr' },
        exclude: { stream: 'stdout' },
      },
    ])
  })

  test('a level filtered alone clears itself, and hides nothing more', () => {
    const level = byField(
      runtimeLogQuickFilters(line('error'), filtered({ levels: ['error'] })),
    ).level
    expect(level).toEqual({
      field: 'level',
      active: true,
      patch: { levels: [] },
    })
  })

  test('hiding a level keeps the other checked ones', () => {
    const level = byField(
      runtimeLogQuickFilters(
        line('warn'),
        filtered({ levels: ['warn', 'error'] }),
      ),
    ).level
    expect(level?.active).toBe(false)
    expect(level?.patch).toEqual({ levels: ['warn'] })
    expect(level?.exclude).toEqual({ levels: ['error'] })
  })

  test('a stream in use clears itself, with nothing left to hide', () => {
    const stream = byField(
      runtimeLogQuickFilters(line('info'), filtered({ stream: 'stderr' })),
    ).stream
    expect(stream).toEqual({
      field: 'stream',
      active: true,
      patch: { stream: 'all' },
    })
  })

  test('a project-wide list also offers the resource and its kind', () => {
    const quick = runtimeLogQuickFilters(
      line('error'),
      DEFAULT_RUNTIME_LOG_FILTERS,
      { filterable: true, name: 'Checkout' },
    )
    expect(quick.map((filter) => filter.field)).toEqual([
      'level',
      'resource',
      'resourceType',
      'stream',
    ])
    expect(byField(quick).resource).toEqual({
      field: 'resource',
      active: false,
      patch: {
        resource: { type: 'functions', id: 'checkout', name: 'Checkout' },
      },
    })
    expect(byField(quick).resourceType).toEqual({
      field: 'resourceType',
      active: false,
      patch: { resource: { type: 'functions' } },
    })
  })

  test('a resource the list cannot narrow to offers only its kind', () => {
    const quick = byField(
      runtimeLogQuickFilters(
        line('info', { resourceType: 'databases', resourceId: 'compute1' }),
        DEFAULT_RUNTIME_LOG_FILTERS,
        { filterable: false },
      ),
    )
    expect(quick.resource).toBeUndefined()
    expect(quick.resourceType?.patch).toEqual({
      resource: { type: 'databases' },
    })
  })

  test('a picked resource only clears', () => {
    const quick = byField(
      runtimeLogQuickFilters(
        line('error'),
        filtered({ resource: { type: 'functions', id: 'checkout' } }),
        { filterable: true, name: 'Checkout' },
      ),
    )
    expect(quick.resource).toEqual({
      field: 'resource',
      active: true,
      patch: { resource: { type: null } },
    })
    expect(quick.resourceType).toBeUndefined()
  })

  test('a picked kind clears itself, and still narrows to the resource', () => {
    const quick = byField(
      runtimeLogQuickFilters(
        line('error'),
        filtered({ resource: { type: 'functions' } }),
        { filterable: true, name: 'Checkout' },
      ),
    )
    expect(quick.resourceType).toEqual({
      field: 'resourceType',
      active: true,
      patch: { resource: { type: null } },
    })
    expect(quick.resource?.active).toBe(false)
  })

  test('values the filters do not know offer nothing for them', () => {
    const quick = byField(
      runtimeLogQuickFilters(
        line('info', { resourceType: 'buckets', stream: 'stdin' }),
        DEFAULT_RUNTIME_LOG_FILTERS,
        { filterable: true },
      ),
    )
    expect(Object.keys(quick)).toEqual(['level'])
  })
})
