/**
 * React Query hooks for Analytics (web analytics properties, stats and events)
 *
 * The Analytics API is project-scoped (`sdk.forProject(projectId).analytics`).
 * All list/detail data is fetched through exported functions so route loaders and
 * hooks share the exact same query configuration (see AGENTS.md "QueryOptions Pattern").
 */

import {
  queryOptions,
  useMutation,
  useQueries,
  useQuery,
  useQueryClient,
  keepPreviousData,
  type Query as CachedQuery,
} from '@tanstack/react-query'
import { useCallback, useMemo, useState } from 'react'
import { endOfDay, startOfDay, subDays, subHours, subYears } from 'date-fns'
import type { DateRange } from 'react-day-picker'
import { normalizeUsageDateRangeSelection } from '@/lib/usage/usage-date-range'
import { resolveUsageChartIntervalWithin } from '@/lib/usage/chart-interval'
import {
  AnalyticsDimension,
  AnalyticsInterval,
  type AnalyticsPropertyType,
  ID,
  Query,
  type Models,
} from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  analyticsFilterQueries,
  analyticsFiltersKey,
  isAnalyticsFilterShapeSupported,
  type AnalyticsFilter,
} from '@/lib/analytics/analytics-filters'

/** Shared empty default so callers without filters get stable references. */
const NO_FILTERS: readonly AnalyticsFilter[] = []
import {
  DEFAULT_PAGE_SIZE,
  DEFAULT_STALE_TIME,
  isClientQueryEnabled,
} from './constants'

/**
 * An analytics window, always concrete ISO 8601 bounds mapped onto the API's
 * `startAt` / `endAt`.
 *
 * The shorthand form (`dateRange: '30d'`) was removed when the page adopted the
 * shared `DateRangePicker`: every selection now produces real bounds, so a
 * shorthand branch would have been dead code that still looked live. The API
 * still accepts `dateRange`; nothing in the console needs it.
 */
export type AnalyticsRange = { startAt: string; endAt: string }

/**
 * How long an analytics read may take before its query is failed.
 *
 * The SDK sets no request timeout, so a stalled connection leaves the query
 * fetching forever. `useRefreshAnalyticsProperty` waits for a refresh to settle
 * before clearing its flag, so without a bound one stalled read would leave the
 * refresh control spinning and - since `RefreshButton` disables itself while
 * refreshing - unclickable. Verified with query-core: one queryFn that never
 * resolves keeps `refetchQueries` pending indefinitely while every other query
 * settles normally.
 *
 * With a timeout the query fails instead, the panel shows its own error, and the
 * refresh finishes.
 *
 * Deliberately generous. This is a backstop against a request that will never
 * arrive, not a latency budget - a read that is merely slow should still be
 * allowed to land. It was 20s, which turned out to sit right on top of real
 * breakdown latency against staging (four panels measured at 20.3s), so it was
 * rejecting queries whose responses then arrived a fraction of a second later
 * with a 200. Raising it costs nothing: a genuinely dead request still settles,
 * just later, and nothing else keys off this value.
 */
const READ_TIMEOUT_MS = 60_000

/**
 * Reject if `request` has not settled within `READ_TIMEOUT_MS`.
 *
 * Note this does not abort the underlying HTTP request - the console SDK takes
 * no AbortSignal - it only stops the query from waiting on it. A late response
 * is ignored, since React Query has already settled the query.
 */
export async function withReadTimeout<T>(
  operation: string,
  request: Promise<T>,
): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined

  try {
    return await Promise.race([
      request,
      new Promise<never>((_resolve, reject) => {
        timer = setTimeout(
          () =>
            reject(
              new Error(
                `Analytics ${operation} timed out after ${READ_TIMEOUT_MS / 1000}s`,
              ),
            ),
          READ_TIMEOUT_MS,
        )
      }),
    ])
  } finally {
    clearTimeout(timer)
  }
}

/** Rows requested per breakdown panel; panels show fewer until expanded. */
export const ANALYTICS_BREAKDOWN_LIMIT = 30

/** Conventional event name used for the pageview time series. */
export const ANALYTICS_PAGEVIEW_EVENT = 'pageview'

/**
 * Events the trackers send on their own (see the setup wizard's snippet
 * notes): the web tracker's automatic events plus the mobile SDKs' screen,
 * lifecycle, install and push events. Everything else is a custom event the app tracks
 * explicitly.
 */
export const ANALYTICS_AUTOMATIC_EVENTS: ReadonlySet<string> = new Set([
  ANALYTICS_PAGEVIEW_EVENT,
  'outbound_link',
  'file_download',
  'scroll_depth',
  'engagement_time',
  'screen_view',
  'app_backgrounded',
  'app_foregrounded',
  'first_open',
  'app_updated',
  'push_received',
  'push_opened',
])

export function isCustomAnalyticsEvent(
  name: string | null | undefined,
): boolean {
  return !!name && !ANALYTICS_AUTOMATIC_EVENTS.has(name)
}

/**
 * Default picker selection: the last 30 calendar days, inclusive of today.
 *
 * Quantised to day boundaries on purpose. Route loaders and views both call
 * this, and a rolling `to: now` would differ by milliseconds between the two,
 * producing different query keys and an immediate refetch on first paint.
 */
export function getDefaultAnalyticsDateRange(): DateRange {
  const now = new Date()
  return { from: startOfDay(subDays(now, 29)), to: endOfDay(now) }
}

/**
 * Picker selection to API bounds.
 *
 * Returns `undefined` while a selection is incomplete: DayPicker reports
 * `{ from }` with no `to` after the first click, and committing then would fire
 * a request for a half-chosen range.
 *
 * `normalizeUsageDateRangeSelection` handles the end-of-day boundary the same
 * way Usage does: DayPicker returns local midnight for both ends, so a
 * date-only span is expanded to `startOfDay(from) .. endOfDay(to)`. Passing
 * `to` verbatim would exclude the final day and show a range one day short.
 */
export function toAnalyticsRange(
  dateRange: DateRange | undefined,
): AnalyticsRange | undefined {
  if (!dateRange?.from || !dateRange?.to) return undefined
  const normalized = normalizeUsageDateRangeSelection(dateRange)
  if (!normalized?.from || !normalized?.to) return undefined
  return {
    startAt: normalized.from.toISOString(),
    endAt: normalized.to.toISOString(),
  }
}

/** Default window shared by route loaders and views so their keys match. */
export function getDefaultAnalyticsRange(): AnalyticsRange {
  const range = toAnalyticsRange(getDefaultAnalyticsDateRange())
  if (!range) throw new Error('Default analytics range must be complete')
  return range
}

/**
 * `placeholderData` that keeps the previous result on screen while a query
 * re-runs for a moved window: a refresh re-anchoring "Last 24 hours" to now,
 * a new date range or interval. Numbers count and lines morph from where they
 * were instead of the page resetting to dashes and skeletons.
 *
 * Only when nothing but the `varying` key segments (range, interval) changed:
 * a different property, dimension, event, limit or filter is different data
 * and must never borrow the old rows. Filter segments are appended to the key,
 * so a filter change also changes the key length and is excluded here.
 */
function keepPreviousAcrossRange<T>(
  queryKey: readonly unknown[],
  varying: readonly number[],
) {
  return (
    previous: T | undefined,
    previousQuery: { queryKey: readonly unknown[] } | undefined,
  ): T | undefined => {
    const previousKey = previousQuery?.queryKey
    if (previous === undefined || !previousKey) return undefined
    if (previousKey.length !== queryKey.length) return undefined
    const sameData = queryKey.every(
      (part, index) => varying.includes(index) || part === previousKey[index],
    )
    return sameData ? previous : undefined
  }
}

/**
 * The last 24 whole hours: from the start of the hour 23 hours ago to the end
 * of the current hour. Hour-aligned, so the query key only changes hourly.
 */
export function getLast24HoursAnalyticsRange(
  now: Date = new Date(),
): AnalyticsRange {
  const end = new Date(now)
  end.setMinutes(59, 59, 999)
  const start = new Date(now)
  start.setMinutes(0, 0, 0)
  start.setHours(start.getHours() - 23)
  return { startAt: start.toISOString(), endAt: end.toISOString() }
}

/** Stable serialization of a range, used as a query-key segment. */
export function analyticsRangeKey(range: AnalyticsRange): string {
  return `${range.startAt}..${range.endAt}`
}

/**
 * The window of equal length immediately before `range`, used for "vs previous
 * period" comparisons. For a calendar range (`startOfDay .. endOfDay`) this
 * lands exactly on the preceding N calendar days.
 */
export function getPreviousAnalyticsRange(
  range: AnalyticsRange,
): AnalyticsRange {
  const start = new Date(range.startAt).getTime()
  const end = new Date(range.endAt).getTime()
  const span = Math.max(0, end - start) + 1
  return {
    startAt: new Date(start - span).toISOString(),
    endAt: new Date(start - 1).toISOString(),
  }
}

/**
 * What the current window is compared against.
 * - `previous`: the equal-length window immediately before.
 * - `year`: the same calendar window one year earlier (seasonality).
 * - `custom`: any window the user picks; aligned to the current one by bucket.
 */
export type AnalyticsCompareMode = 'off' | 'previous' | 'year' | 'custom'

export const DEFAULT_ANALYTICS_COMPARE_MODE: AnalyticsCompareMode = 'previous'

export function getComparisonAnalyticsRange(
  range: AnalyticsRange,
  mode: AnalyticsCompareMode,
  customRange?: AnalyticsRange | null,
): AnalyticsRange | null {
  switch (mode) {
    case 'previous':
      return getPreviousAnalyticsRange(range)
    case 'year':
      return {
        startAt: subYears(new Date(range.startAt), 1).toISOString(),
        endAt: subYears(new Date(range.endAt), 1).toISOString(),
      }
    case 'custom':
      return customRange ?? null
    default:
      return null
  }
}

/**
 * Chart bucket sizes offered in the console. Values deliberately reuse the
 * shared usage interval ids (`1h` / `1d`) so the analytics chart can use the
 * same interval toggle, axis and brush helpers as Usage and Firewall.
 */
export type AnalyticsChartInterval = '1h' | '1d'

export const ANALYTICS_CHART_INTERVALS: readonly AnalyticsChartInterval[] = [
  '1h',
  '1d',
]

export const DEFAULT_ANALYTICS_CHART_INTERVAL: AnalyticsChartInterval = '1d'

export function resolveAnalyticsChartInterval(
  interval: AnalyticsChartInterval,
  dateRange: DateRange | undefined,
): AnalyticsChartInterval {
  return resolveUsageChartIntervalWithin(
    interval,
    dateRange,
    ANALYTICS_CHART_INTERVALS,
  )
}

function toApiInterval(interval: AnalyticsChartInterval): AnalyticsInterval {
  return interval === '1h'
    ? AnalyticsInterval.OneHour
    : AnalyticsInterval.OneDay
}

/** Zero-filled metric used while loading or when a property has no data yet. */
export const EMPTY_ANALYTICS_METRIC: Models.AnalyticsMetric = {
  visitors: 0,
  sessions: 0,
  pageviews: 0,
  events: 0,
  visits: 0,
  bounceRate: 0,
  visitDuration: 0,
  viewsPerVisit: 0,
  scrollDepth: 0,
  engagementTime: 0,
}

// ─── Properties ─────────────────────────────────────────────────────────────

/**
 * Properties are paginated and searched server side via
 * `listProperties({ queries, search, total })`.
 */
export async function fetchAnalyticsProperties(
  projectId: string,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
) {
  if (!projectId) {
    return { properties: [] as Models.AnalyticsProperty[], total: 0 }
  }

  const response = await withReadTimeout(
    'listProperties',
    sdk.forProject(projectId).analytics.listProperties({
      queries: [
        Query.orderDesc('$createdAt'),
        Query.limit(limit),
        Query.offset(page * limit),
      ],
      search: search?.trim() || undefined,
      total: true,
    }),
  )

  return {
    properties: response.properties || [],
    total: response.total || 0,
  }
}

export function analyticsPropertiesQueryOptions(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
) {
  return queryOptions({
    queryKey: ['analytics', 'properties', projectId, page, limit, search ?? ''],
    queryFn: () => fetchAnalyticsProperties(projectId!, page, limit, search),
    enabled: !!projectId && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useAnalyticsProperties(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    analyticsPropertiesQueryOptions(projectId, page, limit, search),
  )

  return {
    properties: data?.properties ?? [],
    total: data?.total ?? 0,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

export async function fetchAnalyticsProperty(
  projectId: string,
  propertyId: string,
) {
  return await withReadTimeout(
    'getProperty',
    sdk.forProject(projectId).analytics.getProperty({ propertyId }),
  )
}

export function analyticsPropertyQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['analytics', 'property', projectId, propertyId],
    queryFn: () => fetchAnalyticsProperty(projectId!, propertyId!),
    enabled: !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && propertyId ? 5 * 60 * 1000 : 0,
  })
}

export function useAnalyticsProperty(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    analyticsPropertyQueryOptions(projectId, propertyId),
  )

  return { property: data, isLoading, isFetching, error, refetch }
}

// ─── Stats ──────────────────────────────────────────────────────────────────

/**
 * Property-wide aggregate: no dimensions and no interval, which is the only
 * shape the API populates `bounceRate`, `visitDuration`, `viewsPerVisit`,
 * `scrollDepth` and `engagementTime` on. It is always a single row.
 */
export async function fetchAnalyticsStats(
  projectId: string,
  propertyId: string,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const response = await withReadTimeout(
    'stats',
    sdk.forProject(projectId).analytics.listMetrics({
      propertyId,
      queries: analyticsFilterQueries(filters),
      startAt: range.startAt,
      endAt: range.endAt,
    }),
  )

  return response.metrics?.[0] ?? EMPTY_ANALYTICS_METRIC
}

export function analyticsStatsQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const queryKey = [
    'analytics',
    'stats',
    projectId,
    propertyId,
    analyticsRangeKey(range),
    ...analyticsFiltersKey(filters),
  ]
  return queryOptions({
    queryKey,
    queryFn: () => fetchAnalyticsStats(projectId!, propertyId!, range, filters),
    placeholderData: keepPreviousAcrossRange<
      Awaited<ReturnType<typeof fetchAnalyticsStats>>
    >(queryKey, [4]),
    enabled:
      !!projectId &&
      !!propertyId &&
      isClientQueryEnabled &&
      isAnalyticsFilterShapeSupported(filters, { kind: 'flat' }),
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && propertyId ? 5 * 60 * 1000 : 0,
  })
}

export function useAnalyticsStats(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    analyticsStatsQueryOptions(projectId, propertyId, range, filters),
  )

  return {
    stats: data,
    isLoading,
    isFetching,
    error,
    refetch,
    /** The active filters can't be applied to a flat aggregate. */
    unsupported: !isAnalyticsFilterShapeSupported(filters, { kind: 'flat' }),
  }
}

/**
 * Stats for every property in the list view. `listProperties` does not embed
 * metrics, so the list fans out one stats read per property. Each query is
 * independent, so a property whose stats fail still renders its card.
 */
export function useAnalyticsPropertiesStats(
  projectId: string | null | undefined,
  propertyIds: string[],
  range: AnalyticsRange = getDefaultAnalyticsRange(),
) {
  const results = useQueries({
    queries: propertyIds.map((propertyId) =>
      analyticsStatsQueryOptions(projectId, propertyId, range),
    ),
  })

  const statsByPropertyId: Record<string, Models.AnalyticsMetric> = {}
  propertyIds.forEach((propertyId, index) => {
    const data = results[index]?.data
    if (data) statsByPropertyId[propertyId] = data
  })

  return {
    statsByPropertyId,
    isLoading: results.some((result) => result.isLoading),
  }
}

// ─── Events ─────────────────────────────────────────────────────────────────

/** Distinct event names ranked by visitors: a breakdown on `eventName`. */
export async function fetchAnalyticsEvents(
  projectId: string,
  propertyId: string,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  limit: number = ANALYTICS_BREAKDOWN_LIMIT,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const response = await withReadTimeout(
    'events',
    sdk.forProject(projectId).analytics.listMetrics({
      propertyId,
      dimensions: [AnalyticsDimension.EventName],
      queries: analyticsFilterQueries(filters),
      startAt: range.startAt,
      endAt: range.endAt,
      limit,
    }),
  )

  return {
    events: response.metrics || [],
    total: response.total || 0,
  }
}

export function analyticsEventsQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  limit: number = ANALYTICS_BREAKDOWN_LIMIT,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const queryKey = [
    'analytics',
    'events',
    projectId,
    propertyId,
    analyticsRangeKey(range),
    limit,
    ...analyticsFiltersKey(filters),
  ]
  return queryOptions({
    queryKey,
    queryFn: () =>
      fetchAnalyticsEvents(projectId!, propertyId!, range, limit, filters),
    placeholderData: keepPreviousAcrossRange<
      Awaited<ReturnType<typeof fetchAnalyticsEvents>>
    >(queryKey, [4]),
    enabled: !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && propertyId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Refetch every analytics query belonging to one property: stats, events, the
 * event series, breakdowns and the property document. Matching on the key
 * prefix plus the property ID means panels added later are covered without
 * having to extend a hardcoded key list.
 */
export function useRefreshAnalyticsProperty(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  const matchesProperty = useCallback(
    (query: CachedQuery) => {
      if (!projectId || !propertyId) return false
      const [scope, resource] = query.queryKey
      if (scope !== 'analytics') return false
      // The setup wizard's first-event probe drives itself on a
      // refetchInterval, so it is never part of a manual refresh. It is not
      // mounted on this page anyway; excluding it keeps that true if it ever is.
      if (resource === 'first-event') return false
      return (
        query.queryKey.includes(projectId) &&
        query.queryKey.includes(propertyId)
      )
    },
    [projectId, propertyId],
  )

  /**
   * A flag we own, set on click and cleared when the work settles - the same
   * shape `RefreshControls` uses for usage and the Postgres pages.
   *
   * An earlier version derived this from `useIsFetching` instead. That reports
   * fetch activity accurately, but it changes on its own between clicks, so the
   * value `RefreshButton` sees does not simply go true-then-false per press, and
   * the button's spin only stops when it observes that transition. Matching the
   * pattern the other pages already use keeps that contract.
   *
   * Awaiting the refresh is only safe because `READ_TIMEOUT_MS` bounds every
   * read: this flag waits for all of them, so one request that never settled
   * would pin it on forever.
   */
  const [isRefreshing, setIsRefreshing] = useState(false)

  const refresh = useCallback(async () => {
    if (!projectId || !propertyId) return

    setIsRefreshing(true)
    try {
      // Two calls, because neither covers every query on the page (both
      // measured against query-core):
      //
      // `refetchQueries` with `type: 'all'` refetches what is on screen plus
      // queries whose panel is unmounted but still cached. It does NOT touch a
      // query whose observer is mounted-but-disabled, which is exactly what a
      // dimension panel's hidden tabs are - so on its own it left a hidden tab
      // showing pre-refresh numbers for as long as its cache entry lived.
      //
      // `invalidateQueries` marks those stale so they refetch when their tab is
      // shown. `refetchType: 'none'` because the call above already refetched
      // everything active; without it the visible panels would fetch twice.
      //
      // allSettled, so one failing query still clears the flag - failures
      // surface through each query's own error state.
      await Promise.allSettled([
        queryClient.refetchQueries({ type: 'all', predicate: matchesProperty }),
        queryClient.invalidateQueries({
          predicate: matchesProperty,
          refetchType: 'none',
        }),
      ])
    } finally {
      setIsRefreshing(false)
    }
  }, [queryClient, matchesProperty, projectId, propertyId])

  return { refresh, isRefreshing }
}

/**
 * The Appwrite Site serving a property's domain, if any: the proxy rule for
 * that domain (or its www. variant) that deploys a site. Properties and sites
 * aren't linked by ID, so the domain is the join.
 */
export function useAnalyticsLinkedSite(
  projectId: string | null | undefined,
  domain: string | null | undefined,
  enabled: boolean = true,
) {
  const host = (domain ?? '')
    .trim()
    .toLowerCase()
    .replace(/^https?:\/\//, '')
    .split('/')[0]
    .replace(/^www\./, '')
  const { data } = useQuery({
    queryKey: ['analytics', 'linked-site', projectId, host],
    queryFn: async () => {
      const response = await withReadTimeout(
        'linked site',
        sdk.forProject(projectId!).proxy.listRules({
          queries: [
            Query.equal('domain', [host, `www.${host}`]),
            Query.equal('deploymentResourceType', 'site'),
            Query.limit(1),
          ],
        }),
      )
      const rule = response.rules?.[0] as
        | (Models.ProxyRule & { deploymentResourceId?: string })
        | undefined
      return rule?.deploymentResourceId || null
    },
    enabled: enabled && !!projectId && !!host && isClientQueryEnabled,
    staleTime: 5 * 60 * 1000,
    retry: false,
    refetchOnWindowFocus: false,
  })
  return { siteId: data ?? null }
}

/** How often the setup wizard asks whether the first event has landed. */
const FIRST_EVENT_POLL_INTERVAL = 5000

/**
 * Poll a freshly created property until its first event arrives, so the setup
 * wizard can confirm that tracking actually works. Polling stops as soon as an
 * event is seen, and never starts unless `enabled`.
 */
export function useAnalyticsFirstEvent(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  enabled: boolean = true,
) {
  const isEnabled =
    !!projectId && !!propertyId && enabled && isClientQueryEnabled

  const { data, isFetching } = useQuery({
    queryKey: ['analytics', 'first-event', projectId, propertyId],
    queryFn: () =>
      fetchAnalyticsEvents(projectId!, propertyId!, {
        startAt: subHours(new Date(), 24).toISOString(),
        endAt: new Date().toISOString(),
      }),
    enabled: isEnabled,
    retry: false,
    staleTime: 0,
    gcTime: 0,
    refetchOnWindowFocus: false,
    refetchInterval: (query) =>
      (query.state.data?.total ?? 0) > 0 ? false : FIRST_EVENT_POLL_INTERVAL,
  })

  return {
    eventReceived: (data?.total ?? 0) > 0,
    firstEventName: data?.events?.[0]?.value,
    isChecking: isFetching,
  }
}

/** The API's largest breakdown, for reads that rows ranked by visitors would cut. */
const ANALYTICS_MAX_BREAKDOWN_LIMIT = 500

/**
 * When imported history starts, for "All time". Only the days before the
 * property was created are read: live events can't be there, so it stays cheap.
 */
export function useAnalyticsImportedSince(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  createdAt: string | null | undefined,
) {
  const { data } = useQuery({
    queryKey: ['analytics', 'imported-since', projectId, propertyId],
    queryFn: async () => {
      const { events } = await fetchAnalyticsEvents(
        projectId!,
        propertyId!,
        { startAt: new Date(0).toISOString(), endAt: createdAt! },
        ANALYTICS_MAX_BREAKDOWN_LIMIT,
      )
      const dates = (events as AnalyticsSeenMetric[]).flatMap((event) =>
        event.firstSeen ? [event.firstSeen] : [],
      )
      return dates.sort()[0] ?? null
    },
    enabled: !!projectId && !!propertyId && !!createdAt && isClientQueryEnabled,
    staleTime: 5 * 60 * 1000,
    refetchOnWindowFocus: false,
  })
  return data ?? undefined
}

export function useAnalyticsEvents(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  limit: number = ANALYTICS_BREAKDOWN_LIMIT,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    analyticsEventsQueryOptions(projectId, propertyId, range, limit, filters),
  )

  return {
    events: data?.events ?? [],
    total: data?.total ?? 0,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

/**
 * Time series of visitors / sessions / events. With `eventName` null it
 * covers every event (the property-wide trend); with a name it is scoped to
 * that event.
 */
export async function fetchAnalyticsEventMetrics(
  projectId: string,
  propertyId: string,
  eventName: string | null = null,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  interval: AnalyticsChartInterval = DEFAULT_ANALYTICS_CHART_INTERVAL,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const queries = [
    ...(eventName ? [Query.equal('eventName', [eventName])] : []),
    ...(analyticsFilterQueries(filters) ?? []),
  ]
  const response = await withReadTimeout(
    'event metrics',
    sdk.forProject(projectId).analytics.listMetrics({
      propertyId,
      interval: toApiInterval(interval),
      queries: queries.length > 0 ? queries : undefined,
      startAt: range.startAt,
      endAt: range.endAt,
    }),
  )

  // Not in the Console SDK until it is regenerated after the cloud API ships them.
  const history = response as typeof response & {
    summarized?: boolean
    summarizedExcluded?: boolean
    importedExcluded?: boolean
  }

  return {
    points: response.metrics || [],
    total: response.total || 0,
    /** Days past raw retention were read from daily totals. */
    summarized: history.summarized === true,
    /** The read stopped at raw retention: this view needs detail daily totals lack. */
    summarizedExcluded: history.summarizedExcluded === true,
    /** Imported days fall in the range, but this view can't read them. */
    importedExcluded: history.importedExcluded === true,
  }
}

export function analyticsEventMetricsQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  eventName: string | null = null,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  interval: AnalyticsChartInterval = DEFAULT_ANALYTICS_CHART_INTERVAL,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const queryKey = [
    'analytics',
    'event-metrics',
    projectId,
    propertyId,
    eventName ?? '*',
    analyticsRangeKey(range),
    interval,
    ...analyticsFiltersKey(filters),
  ]
  return queryOptions({
    queryKey,
    // Range and interval: the chart re-buckets the old points onto the new
    // grid until the new series lands.
    placeholderData: keepPreviousAcrossRange<
      Awaited<ReturnType<typeof fetchAnalyticsEventMetrics>>
    >(queryKey, [5, 6]),
    queryFn: () =>
      fetchAnalyticsEventMetrics(
        projectId!,
        propertyId!,
        eventName,
        range,
        interval,
        filters,
      ),
    enabled: !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && propertyId ? 5 * 60 * 1000 : 0,
  })
}

export function useAnalyticsEventMetrics(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  eventName: string | null = null,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  interval: AnalyticsChartInterval = DEFAULT_ANALYTICS_CHART_INTERVAL,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    analyticsEventMetricsQueryOptions(
      projectId,
      propertyId,
      eventName,
      range,
      interval,
      filters,
    ),
  )

  return {
    data,
    points: data?.points ?? [],
    total: data?.total ?? 0,
    isLoading,
    isFetching,
    error,
    refetch,
  }
}

// ─── Live visitors ──────────────────────────────────────────────────────────

/**
 * "Online now" means a unique visitor with any event in the last five minutes.
 *
 * There is no presence channel in the Analytics API, so liveness is inferred
 * from recent activity. Five minutes is the common convention (Plausible,
 * GA4 "realtime" cards use 5-30 min): long enough to cover someone reading a
 * page without firing events, short enough that people who left drop off
 * quickly. The flat aggregate deduplicates visitors across the window.
 */
export const ANALYTICS_LIVE_WINDOW_MINUTES = 5

/** How often the counter re-reads while the tab is visible. */
export const ANALYTICS_LIVE_POLL_INTERVAL_MS = 30_000

function liveRange(): AnalyticsRange {
  const now = new Date()
  return {
    startAt: new Date(
      now.getTime() - ANALYTICS_LIVE_WINDOW_MINUTES * 60_000,
    ).toISOString(),
    endAt: now.toISOString(),
  }
}

export async function fetchAnalyticsLiveVisitors(
  projectId: string,
  propertyId: string,
) {
  const range = liveRange()
  const response = await withReadTimeout(
    'live visitors',
    sdk.forProject(projectId).analytics.listMetrics({
      propertyId,
      startAt: range.startAt,
      endAt: range.endAt,
    }),
  )
  return {
    visitors: response.metrics?.[0]?.visitors ?? 0,
    /** Of those, the identified ones (signed in, or sent with a user ID). */
    users: response.metrics?.[0]?.users ?? 0,
    checkedAt: range.endAt,
  }
}

/**
 * Polls while `enabled` (pass document visibility so a background tab stops
 * polling). The window is computed per fetch, so the key stays stable and
 * the previous count stays on screen between polls.
 */
export function useAnalyticsLiveVisitors(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  enabled: boolean = true,
) {
  const { data, isLoading, isFetching, error } = useQuery({
    queryKey: ['analytics', 'live', projectId, propertyId],
    queryFn: () => fetchAnalyticsLiveVisitors(projectId!, propertyId!),
    enabled: !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: 0,
    retry: false,
    refetchOnWindowFocus: true,
    refetchInterval: enabled ? ANALYTICS_LIVE_POLL_INTERVAL_MS : false,
    refetchIntervalInBackground: false,
    placeholderData: keepPreviousData,
  })

  return {
    visitors: data?.visitors,
    users: data?.users,
    checkedAt: data?.checkedAt,
    isLoading,
    isFetching,
    error,
  }
}

/** Pages with the most live visitors; only fetched while the popover is open. */
export function useAnalyticsLivePages(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  enabled: boolean,
  limit: number = 5,
) {
  const { data, isLoading } = useQuery({
    queryKey: ['analytics', 'live-pages', projectId, propertyId, limit],
    queryFn: async () => {
      const range = liveRange()
      const response = await withReadTimeout(
        'live pages',
        sdk.forProject(projectId!).analytics.listMetrics({
          propertyId: propertyId!,
          dimensions: [AnalyticsDimension.Page],
          startAt: range.startAt,
          endAt: range.endAt,
          limit,
        }),
      )
      return response.metrics || []
    },
    enabled: enabled && !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: 0,
    retry: false,
    refetchInterval: enabled ? ANALYTICS_LIVE_POLL_INTERVAL_MS : false,
    refetchIntervalInBackground: false,
    placeholderData: keepPreviousData,
  })

  return { pages: data ?? [], isLoading }
}

/**
 * User IDs active in the live window, most active first. Fetched only while
 * someone identified is live, for the avatars beside the counter.
 */
export function useAnalyticsLiveUsers(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  enabled: boolean,
  limit: number = 20,
) {
  const { data, isLoading } = useQuery({
    queryKey: ['analytics', 'live-users', projectId, propertyId, limit],
    queryFn: async () => {
      const range = liveRange()
      const response = await withReadTimeout(
        'live users',
        sdk.forProject(projectId!).analytics.listMetrics({
          propertyId: propertyId!,
          dimensions: [AnalyticsDimension.UserId],
          startAt: range.startAt,
          endAt: range.endAt,
          limit,
        }),
      )
      // Every live user is one visitor, so rank by what they're doing.
      return (response.metrics || [])
        .filter((row): row is typeof row & { value: string } => !!row.value)
        .sort((a, b) => b.events - a.events)
    },
    enabled: enabled && !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: 0,
    retry: false,
    refetchInterval: enabled ? ANALYTICS_LIVE_POLL_INTERVAL_MS : false,
    refetchIntervalInBackground: false,
    placeholderData: keepPreviousData,
  })

  return { users: data ?? [], isLoading }
}

// ─── Breakdowns ─────────────────────────────────────────────────────────────

/** Ranked values for one dimension, already sorted by visitors desc. */
export async function fetchAnalyticsBreakdown(
  projectId: string,
  propertyId: string,
  dimension: AnalyticsDimension,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  limit: number = ANALYTICS_BREAKDOWN_LIMIT,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
  propKey?: string,
) {
  const response = await withReadTimeout(
    'breakdown',
    sdk.forProject(projectId).analytics.listMetrics({
      propertyId,
      dimensions: [dimension],
      queries: analyticsFilterQueries(filters),
      startAt: range.startAt,
      endAt: range.endAt,
      limit,
      propKey,
    }),
  )

  return {
    breakdown: response.metrics || [],
    total: response.total || 0,
  }
}

export function analyticsBreakdownQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  dimension: AnalyticsDimension,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  limit: number = ANALYTICS_BREAKDOWN_LIMIT,
  enabled: boolean = true,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
  propKey?: string,
) {
  const queryKey = [
    'analytics',
    'breakdown',
    projectId,
    propertyId,
    dimension,
    analyticsRangeKey(range),
    limit,
    ...analyticsFiltersKey(filters),
    ...(propKey ? ['propKey', propKey] : []),
  ]
  return queryOptions({
    queryKey,
    // Never across a tab switch (dimension) - only a moved window.
    placeholderData: keepPreviousAcrossRange<
      Awaited<ReturnType<typeof fetchAnalyticsBreakdown>>
    >(queryKey, [5]),
    queryFn: () =>
      fetchAnalyticsBreakdown(
        projectId!,
        propertyId!,
        dimension,
        range,
        limit,
        filters,
        propKey,
      ),
    // Panels only request the dimension of their visible tab, so 21 dimensions
    // never fan out into 21 requests on mount.
    enabled:
      enabled &&
      !!projectId &&
      !!propertyId &&
      isClientQueryEnabled &&
      isAnalyticsFilterShapeSupported(filters, {
        kind: 'breakdown',
        dimension,
      }),
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && propertyId ? 5 * 60 * 1000 : 0,
  })
}

export function useAnalyticsBreakdown(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  dimension: AnalyticsDimension,
  range: AnalyticsRange = getDefaultAnalyticsRange(),
  limit: number = ANALYTICS_BREAKDOWN_LIMIT,
  enabled: boolean = true,
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
  propKey?: string,
) {
  const { data, isLoading, isFetching, error, refetch } = useQuery(
    analyticsBreakdownQueryOptions(
      projectId,
      propertyId,
      dimension,
      range,
      limit,
      enabled,
      filters,
      propKey,
    ),
  )

  return {
    breakdown: data?.breakdown ?? [],
    total: data?.total ?? 0,
    isLoading,
    isFetching,
    error,
    refetch,
    /** The active filters can't be combined with this dimension. */
    unsupported: !isAnalyticsFilterShapeSupported(filters, {
      kind: 'breakdown',
      dimension,
    }),
  }
}

// ─── Releases ───────────────────────────────────────────────────────────────

/** The prop the mobile SDKs send the app version in. */
export const ANALYTICS_APP_VERSION_PROP = 'appVersion'

/**
 * A breakdown row. `firstSeen` and `lastSeen` are in the API response but not
 * yet in the Console SDK's `AnalyticsMetric` model.
 */
type AnalyticsSeenMetric = Models.AnalyticsMetric & {
  firstSeen?: string | null
  lastSeen?: string | null
}

/** An `appVersion` breakdown row. */
export type AnalyticsRelease = AnalyticsSeenMetric & { value: string }

/** App versions seen in the range, oldest first by when each was first seen. */
export function useAnalyticsReleases(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange,
  filters: readonly AnalyticsFilter[],
  enabled: boolean,
) {
  const { breakdown, isLoading, error } = useAnalyticsBreakdown(
    projectId,
    propertyId,
    AnalyticsDimension.Props,
    range,
    ANALYTICS_MAX_BREAKDOWN_LIMIT,
    enabled,
    filters,
    ANALYTICS_APP_VERSION_PROP,
  )
  const releases = useMemo(
    () =>
      (breakdown as AnalyticsRelease[])
        .filter((row) => !!row.value)
        // Rows without `firstSeen` (an API older than it) keep the visitor order, last.
        .sort((a, b) =>
          (a.firstSeen ?? '\uffff').localeCompare(b.firstSeen ?? '\uffff'),
        ),
    [breakdown],
  )
  return { releases, isLoading, error }
}

// ─── Mutations ──────────────────────────────────────────────────────────────

export type CreateAnalyticsPropertyInput = {
  propertyId?: string
  name: string
  domain?: string
  type?: AnalyticsPropertyType
}

export function useCreateAnalyticsProperty(
  projectId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: CreateAnalyticsPropertyInput) => {
      if (!projectId) throw new Error('Project ID is required')

      return await sdk.forProject(projectId).analytics.createProperty({
        propertyId: input.propertyId?.trim() || ID.unique(),
        name: input.name.trim(),
        domain: input.domain?.trim() || undefined,
        type: input.type,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['analytics', 'properties', projectId],
      })
    },
  })
}

/**
 * Sparse update: only the keys present here are sent, and the backend leaves
 * every omitted attribute untouched. `false`, `''` and `[]` are meaningful
 * values, so callers must omit unchanged fields rather than passing falsy
 * placeholders.
 */
export type UpdateAnalyticsPropertyInput = {
  propertyId: string
  name?: string
  domain?: string
  enabled?: boolean
  allowedOrigins?: string[]
  identifyUsers?: boolean
  type?: AnalyticsPropertyType
}

export function useUpdateAnalyticsProperty(
  projectId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: UpdateAnalyticsPropertyInput) => {
      if (!projectId) throw new Error('Project ID is required')

      return await sdk.forProject(projectId).analytics.updateProperty({
        propertyId: input.propertyId,
        ...(input.name !== undefined && { name: input.name }),
        ...(input.domain !== undefined && { domain: input.domain }),
        ...(input.enabled !== undefined && { enabled: input.enabled }),
        ...(input.allowedOrigins !== undefined && {
          allowedOrigins: input.allowedOrigins,
        }),
        ...(input.identifyUsers !== undefined && {
          identifyUsers: input.identifyUsers,
        }),
        ...(input.type !== undefined && { type: input.type }),
      })
    },
    onSuccess: async (property) => {
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: ['analytics', 'property', projectId, property.$id],
        }),
        queryClient.refetchQueries({
          queryKey: ['analytics', 'properties', projectId],
        }),
      ])
    },
  })
}

export function useDeleteAnalyticsProperty(
  projectId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (propertyId: string) => {
      if (!projectId) throw new Error('Project ID is required')

      return await sdk
        .forProject(projectId)
        .analytics.deleteProperty({ propertyId })
    },
    onSuccess: async (_result, propertyId) => {
      queryClient.removeQueries({
        queryKey: ['analytics', 'property', projectId, propertyId],
      })
      await queryClient.refetchQueries({
        queryKey: ['analytics', 'properties', projectId],
      })
    },
  })
}

// ─── Annotations ────────────────────────────────────────────────────────────

/** The API's page cap. */
const ANALYTICS_ANNOTATIONS_PAGE_SIZE = 100
/** Bounds one chart window to 1,000 notes. */
const ANALYTICS_ANNOTATIONS_MAX_PAGES = 10

export async function fetchAnalyticsAnnotations(
  projectId: string,
  propertyId: string,
  range: AnalyticsRange,
) {
  const annotations: Models.AnalyticsAnnotation[] = []
  for (let page = 0; page < ANALYTICS_ANNOTATIONS_MAX_PAGES; page++) {
    const last = annotations.at(-1)
    const response = await withReadTimeout(
      'listAnnotations',
      sdk.forProject(projectId).analytics.listAnnotations({
        propertyId,
        queries: [
          Query.greaterThanEqual('date', range.startAt),
          Query.lessThanEqual('date', range.endAt),
          Query.orderAsc('date'),
          Query.limit(ANALYTICS_ANNOTATIONS_PAGE_SIZE),
          ...(last ? [Query.cursorAfter(last.$id)] : []),
        ],
      }),
    )
    annotations.push(...(response.annotations ?? []))
    if (
      (response.annotations ?? []).length < ANALYTICS_ANNOTATIONS_PAGE_SIZE ||
      annotations.length >= response.total
    )
      break
  }
  return annotations
}

export function analyticsAnnotationsQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange,
) {
  return queryOptions({
    queryKey: [
      'analytics',
      'annotations',
      projectId,
      propertyId,
      analyticsRangeKey(range),
    ],
    queryFn: () => fetchAnalyticsAnnotations(projectId!, propertyId!, range),
    enabled: !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
  })
}

export function useAnalyticsAnnotations(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange,
) {
  const { data } = useQuery(
    analyticsAnnotationsQueryOptions(projectId, propertyId, range),
  )
  return { annotations: data ?? [] }
}

/**
 * Display names of the members who wrote notes, by user ID. A user who has
 * left the organization has no membership, so is missing from the map.
 */
export function useAnalyticsAnnotationAuthors(
  organizationId: string | null | undefined,
  userIds: readonly string[],
) {
  const { data } = useQuery({
    queryKey: ['analytics', 'annotation-authors', organizationId, userIds],
    queryFn: async () => {
      const chunks: string[][] = []
      // A query takes at most 100 values.
      for (let index = 0; index < userIds.length; index += 100) {
        chunks.push(userIds.slice(index, index + 100))
      }
      const responses = await Promise.all(
        chunks.map((chunk) =>
          sdk.forConsole.teams.listMemberships({
            teamId: organizationId!,
            queries: [Query.equal('userId', chunk), Query.limit(chunk.length)],
          }),
        ),
      )
      return new Map(
        responses.flatMap((response) =>
          response.memberships.map(
            (membership) => [membership.userId, membership.userName] as const,
          ),
        ),
      )
    },
    enabled: !!organizationId && userIds.length > 0 && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
  })
  return { authors: data }
}

export type SaveAnalyticsAnnotationInput = {
  /** Omit to create a note. */
  annotationId?: string
  date: string
  content: string
}

export function useSaveAnalyticsAnnotation(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: SaveAnalyticsAnnotationInput) => {
      if (!projectId || !propertyId) throw new Error('Property is required')
      const analytics = sdk.forProject(projectId).analytics
      const params = {
        propertyId,
        date: input.date,
        content: input.content.trim(),
      }
      return input.annotationId
        ? await analytics.updateAnnotation({
            ...params,
            annotationId: input.annotationId,
          })
        : await analytics.createAnnotation({
            ...params,
            annotationId: ID.unique(),
          })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['analytics', 'annotations', projectId, propertyId],
      })
    },
  })
}

export function useDeleteAnalyticsAnnotation(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (annotationId: string) => {
      if (!projectId || !propertyId) throw new Error('Property is required')
      await sdk.forProject(projectId).analytics.deleteAnnotation({
        propertyId,
        annotationId,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['analytics', 'annotations', projectId, propertyId],
      })
    },
  })
}
