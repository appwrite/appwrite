/**
 * React Query hooks for project usage events (overview dashboard).
 */

import {
  queryOptions,
  useQuery,
  useQueries,
  useQueryClient,
  type Query,
  type QueryClient,
} from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { useEffect, useMemo } from 'react'
import type { DateRange } from 'react-day-picker'
import { fetchProjectAlertsFiredOverview } from '@/lib/usage/alerts-usage'
import {
  fetchProjectBandwidthOverview,
  type ProjectBandwidthOverview,
} from '@/lib/usage/bandwidth-events'
import { fetchProjectFirewallTrafficOverview } from '@/lib/usage/firewall-events'
import { resolveFirewallUsageResourceScope } from '@/lib/firewall/usage'
import type { FirewallResourceType } from '@/lib/firewall/conditions'
import {
  fetchProjectExecutionsOverview,
  fetchProjectFunctionExecutionsOverview,
  fetchProjectSiteExecutionsOverview,
  type ProjectExecutionsOverview,
} from '@/lib/usage/executions-events'
import {
  fetchProjectFunctionGbHoursOverview,
  fetchProjectGbHoursOverview,
  fetchProjectSiteGbHoursOverview,
  fetchProjectVideoGbHoursOverview,
  fetchProjectSandboxGbHoursOverview,
  type ProjectGbHoursOverview,
} from '@/lib/usage/gb-hours-events'
import {
  fetchProjectRequestsChartOverview,
  fetchProjectRequestsOverview,
  type ProjectRequestsChartOverview,
  type ProjectRequestsOverview,
} from '@/lib/usage/requests-events'
import {
  fetchProjectRequestsBreakdown,
  REQUESTS_BREAKDOWN_SECTIONS,
  type RequestsBreakdownSection,
  type UsageBreakdownItem,
} from '@/lib/usage/requests-breakdowns'
import {
  fetchProjectBandwidthBreakdown,
  BANDWIDTH_BREAKDOWN_SECTIONS,
  type BandwidthBreakdownSection,
} from '@/lib/usage/bandwidth-breakdowns'
import type { UsageEventBreakdownDimension } from '@/lib/usage/usage-events-common'
import {
  OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT,
  USAGE_BREAKDOWN_DRAWER_LIMIT,
} from '@/lib/usage/breakdown-limits'
import { PREMIUM_GEO_REQUEST_DIMENSIONS } from '@/lib/usage/usage-filter-configs'
import {
  readProjectListRequests,
  writeProjectListRequests,
} from '@/lib/usage/project-list-requests-cache'
import {
  PremiumGeoRequiredError,
  type PremiumGeoState,
} from '@/lib/usage/premium-geo'
import { partitionUsageBreakdownResourceIds } from '@/lib/usage/usage-resources-breakdown'
import {
  fetchProjectImageTransformationsUsageOverview,
  fetchProjectStorageResourceTypeUsageOverview,
  fetchProjectOverviewStorageOverview,
  fetchProjectStorageOverview,
  type StorageBreakdownType,
  type ProjectOverviewStorageOverview,
  type StorageImageTransformationsOverview,
  type StorageResourceTypeUsageOverview,
} from '@/lib/usage/storage-usage'
import type { ProjectStorageOverview } from '@/lib/usage/storage-gauges'
import {
  fetchStorageBreakdownResources,
  normalizeStorageBreakdownResourceIds,
} from '@/lib/usage/resolve-storage-breakdown-resources'
import {
  fetchComputeBreakdownResources,
  normalizeComputeBreakdownResourceIds,
} from '@/lib/usage/resolve-compute-breakdown-resources'
import {
  DEFAULT_USAGE_CHART_INTERVAL,
  resolveUsageChartInterval,
  type UsageChartInterval,
  type UsageChartIntervalPlan,
} from '@/lib/usage/chart-interval'
import {
  getStableUsageChartDateRange,
  getUsageChartQueryRangeKeyPart,
  resolveUsageChartFetchBounds,
  resolveUsageDateBounds,
  shouldRefetchUsageChartOnMount,
} from '@/lib/usage/usage-date-range'
import { hasFiniteLogRetentionHours } from '@/lib/date-range-retention'
import { DEFAULT_STALE_TIME } from './constants'
import {
  fetchProjectDatabaseCollectionsOverview,
  fetchProjectDatabaseDocumentsOverview,
  fetchProjectDatabaseReadsOverview,
  fetchProjectDatabaseWritesOverview,
} from '@/lib/usage/database-usage'
import {
  DATABASE_OPERATIONS_BREAKDOWN_SECTIONS,
  fetchProjectDatabaseReadsBreakdown,
  fetchProjectDatabaseWritesBreakdown,
  type DatabaseOperationsBreakdownSection,
} from '@/lib/usage/database-operations-breakdowns'
import {
  fetchDatabaseBreakdownResources,
  normalizeDatabaseBreakdownResourceIds,
} from '@/lib/usage/resolve-database-breakdown-resources'
import {
  fetchTableBreakdownResources,
  normalizeTableBreakdownResourceLabels,
} from '@/lib/usage/resolve-table-breakdown-resources'
import {
  fetchProjectRealtimeBandwidthOverview,
  fetchProjectRealtimeConnectionsOverview,
  fetchProjectRealtimeMessagesOverview,
} from '@/lib/usage/realtime-usage'
import {
  AUTH_MAU_GAUGE_METRIC,
  type AuthActiveUsersGaugeMetric,
  type AuthUsageChartOverview,
  fetchProjectAuthMauOverview,
  fetchProjectAuthEmailOverview,
  fetchProjectAuthOtpOverview,
  fetchProjectAuthSignupsOverview,
} from '@/lib/usage/auth-usage'
import {
  fetchProjectAvatarsScreenshotsOverview,
} from '@/lib/usage/avatars-usage'
import {
  fetchProjectMessagingDeliveryTotals,
  fetchProjectMessagingFailedOverview,
  fetchProjectMessagingMessageDeliveries,
  fetchProjectMessagingMessageTotals,
  fetchProjectMessagingMessagesOverview,
  fetchProjectMessagingProviderOverview,
  fetchProjectMessagingSmsOverview,
  fetchProjectMessagingTargetsOverview,
  fetchProjectMessagingTopMessages,
  fetchProjectMessagingTopicsOverview,
  getMessageDeliveryTotalsRange,
  isMessagingChannel,
  type MessageDeliveryWindow,
  type MessagingChannel,
} from '@/lib/usage/messaging-usage'
import {
  fetchProjectAppsCountOverview,
  fetchProjectAppsInstallsOverview,
} from '@/lib/usage/apps-usage'
import {
  fetchProjectWebhooksCountOverview,
  fetchProjectWebhooksEventsFailedOverview,
  fetchProjectWebhooksEventsSentOverview,
} from '@/lib/usage/webhooks-usage'
import {
  fetchProjectRenditionsOverview,
  fetchProjectVideosCountOverview,
  fetchProjectVideosTrafficBreakdown,
  fetchProjectVideosTrafficOverview,
  type VideosRenditionsEventMetric,
  type VideosTrafficBreakdownDimension,
  type VideosTrafficEventMetric,
} from '@/lib/usage/videos-usage'
import {
  fetchProjectAIUsageBreakdown,
  fetchProjectAIUsageOverview,
  type AIUsageBreakdownDimension,
  type AIUsageEventMetric,
} from '@/lib/usage/ai-usage'
import {
  appendUsageFiltersToQueryKey,
  mergeUsageFetchOptions,
  type UsageFilterQueries,
  usageBreakdownQueries,
} from '@/lib/usage/usage-filter-queries'
import { useUsageSectionFilterQueries } from '@/hooks/use-usage-section-filter-queries'

type UsageChartRangeKeyOptions = {
  dateRangePresetId?: string | null
  logRetentionHours?: number
}

function normalizeDateRangeKey(
  dateRange: DateRange | undefined,
  options?: UsageChartRangeKeyOptions,
): {
  rangeKeyPart: string
  getBounds: () => { from: Date; to: Date }
  /**
   * Rolling windows (last 24h, this month) move with the clock, so their
   * charts refetch on mount once the cached copy is stale. Not when it is
   * fresh: the page's loader has usually just fetched it.
   */
  refetchOnMountRolling: boolean
} {
  const { dateRangePresetId, logRetentionHours } = options ?? {}
  const rangeKeyPart = [
    getUsageChartQueryRangeKeyPart(dateRange, dateRangePresetId),
    logRetentionHours != null && hasFiniteLogRetentionHours(logRetentionHours)
      ? `retention:${logRetentionHours}`
      : null,
  ]
    .filter(Boolean)
    .join('|')

  return {
    rangeKeyPart,
    getBounds: () =>
      dateRangePresetId
        ? resolveUsageChartFetchBounds(dateRange, dateRangePresetId)
        : resolveUsageDateBounds(dateRange),
    refetchOnMountRolling: shouldRefetchUsageChartOnMount(
      getUsageChartQueryRangeKeyPart(dateRange, dateRangePresetId),
    ),
  }
}

function getProjectIdFromUsageQueryKey(
  queryKey: readonly unknown[],
): string | undefined {
  const projectIndex = queryKey.indexOf('project')
  if (projectIndex === -1) return undefined
  const projectId = queryKey[projectIndex + 1]
  return typeof projectId === 'string' ? projectId : undefined
}

export function isUsageQueryKeyForResource(
  queryKey: readonly unknown[],
  projectId: string,
  resourceType: string,
  resourceId: string,
): boolean {
  const projectIndex = queryKey.indexOf('project')
  const resourceIndex = queryKey.indexOf(resourceType)
  return (
    projectIndex >= 0 &&
    queryKey[projectIndex + 1] === projectId &&
    resourceIndex >= 0 &&
    queryKey[resourceIndex + 1] === resourceId
  )
}

/** Keep chart data when filters change, but not when switching projects. */
function keepPreviousUsageChartDataForProject<T>(
  currentProjectId: string | null | undefined,
) {
  return (
    previousData: T | undefined,
    previousQuery: Query<T> | undefined,
  ): T | undefined => {
    if (previousData === undefined || !previousQuery || !currentProjectId) {
      return undefined
    }

    const previousProjectId = getProjectIdFromUsageQueryKey(
      previousQuery.queryKey,
    )
    if (previousProjectId !== currentProjectId) {
      return undefined
    }

    return previousData
  }
}

const usageEventsQueryOptionsBase = {
  staleTime: DEFAULT_STALE_TIME,
  retry: false,
  refetchOnMount: false as const,
  refetchOnWindowFocus: false as const,
  refetchOnReconnect: false as const,
  meta: {
    skipInitialLoader: true,
  },
}

/** Key scope: chart + breakdown, chart only, or breakdown only. */
function usageOverviewQueryScope(
  includeBreakdown: boolean,
  includeChart = true,
): 'overview' | 'chart' | 'breakdown' {
  if (!includeChart) return 'breakdown'
  return includeBreakdown ? 'overview' : 'chart'
}

/** Reuse chart-only or overview cache when toggling breakdown on tab switch. */
function usageOverviewPlaceholderData<T>(
  queryClient: QueryClient,
  projectId: string | null | undefined,
  siblingQueryKey: readonly unknown[],
) {
  return (
    previousData: T | undefined,
    previousQuery: Query<T> | undefined,
  ): T | undefined => {
    const kept = keepPreviousUsageChartDataForProject<T>(projectId)(
      previousData,
      previousQuery,
    )
    if (kept !== undefined) {
      return kept
    }

    if (!projectId) {
      return undefined
    }

    return queryClient.getQueryData<T>(siblingQueryKey)
  }
}

export function bandwidthOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
  includeChart = true,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'bandwidth',
        usageOverviewQueryScope(includeBreakdown, includeChart),
        'project',
        projectId,
        rangeKeyPart,
        includeChart ? interval : null,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectBandwidthOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown, includeChart },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function normalizeFirewallTrafficResource(
  resourceType: FirewallResourceType = 'api',
  resourceId?: string,
): {
  resourceType: FirewallResourceType
  resourceId: string | undefined
  usageResourceType: string
} {
  const scope = resolveFirewallUsageResourceScope(resourceType, resourceId)
  if (resourceType === 'api' || !resourceId?.trim()) {
    return {
      resourceType: 'api',
      resourceId: undefined,
      usageResourceType: scope.usageResourceType,
    }
  }
  return {
    resourceType,
    resourceId: scope.resourceId!,
    usageResourceType: scope.usageResourceType,
  }
}

export function firewallTrafficOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  logRetentionHours?: number,
  resourceType: FirewallResourceType = 'api',
  resourceId?: string,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })
  const resource = normalizeFirewallTrafficResource(resourceType, resourceId)

  return queryOptions({
    queryKey: [
      'usage-events',
      'firewall',
      'traffic',
      'project',
      projectId,
      resource.resourceType,
      resource.resourceId ?? null,
      rangeKeyPart,
      interval,
      logRetentionHours ?? null,
    ],
    queryFn: () =>
      fetchProjectFirewallTrafficOverview(
        projectId!,
        getBounds(),
        interval,
        logRetentionHours,
        resource.resourceId,
        resource.usageResourceType,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectFirewallTrafficOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  logRetentionHours?: number,
  resourceType: FirewallResourceType = 'api',
  resourceId?: string,
  dateRangePresetId?: string | null,
) {
  return useQuery({
    ...firewallTrafficOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      logRetentionHours,
      resourceType,
      resourceId,
      dateRangePresetId,
    ),
    enabled: !!projectId,
  })
}

export function requestsOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
  includeChart = true,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'requests',
        usageOverviewQueryScope(includeBreakdown, includeChart),
        'project',
        projectId,
        rangeKeyPart,
        includeChart ? interval : null,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRequestsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown, includeChart },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function executionsOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
  includeChart = true,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'executions',
        usageOverviewQueryScope(includeBreakdown, includeChart),
        'project',
        projectId,
        rangeKeyPart,
        includeChart ? interval : null,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectExecutionsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown, includeChart },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function functionExecutionsOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'function-executions',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectFunctionExecutionsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Per-function executions sparkline for function list cards (last 24h / rolling range).
 * Scopes usage.listEvents to a single function via resourceId + resourceType.
 */
export function functionExecutionsForFunctionChartQueryOptions(
  projectId: string | null | undefined,
  functionId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return queryOptions({
    queryKey: [
      'usage-events',
      'function-executions',
      'chart',
      'project',
      projectId,
      'function',
      functionId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectFunctionExecutionsOverview(
        projectId!,
        getBounds(),
        interval,
        {
          resourceId: functionId!,
          resourceType: 'function',
          includeBreakdown: false,
        },
      ),
    enabled: !!projectId && !!functionId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId && functionId ? 5 * 60 * 1000 : 0,
  })
}

/** Alerts the project's monitors fired, for the chart above the alerts feed. */
export function useProjectAlertsFiredChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return useQuery({
    queryKey: [
      'usage-events',
      'alerts-fired',
      'chart',
      'project',
      projectId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectAlertsFiredOverview(projectId!, getBounds(), interval),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
  })
}

export function useFunctionExecutionsForFunctionChart(
  projectId: string | null | undefined,
  functionId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useQuery({
    ...functionExecutionsForFunctionChartQueryOptions(
      projectId,
      functionId,
      dateRange,
      interval,
    ),
    enabled: !!projectId && !!functionId && enabled,
  })
}

/**
 * Per-site executions for site overview tiles (last 24h / rolling range).
 * Scopes usage.listEvents to a single site via resourceId + resourceType.
 */
export function siteExecutionsForSiteChartQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return queryOptions({
    queryKey: [
      'usage-events',
      'site-executions',
      'chart',
      'project',
      projectId,
      'site',
      siteId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectSiteExecutionsOverview(projectId!, getBounds(), interval, {
        resourceId: siteId!,
        resourceType: 'site',
        includeBreakdown: false,
      }),
    enabled: !!projectId && !!siteId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
  })
}

export function useSiteExecutionsForSiteChart(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useQuery({
    ...siteExecutionsForSiteChartQueryOptions(
      projectId,
      siteId,
      dateRange,
      interval,
    ),
    enabled: !!projectId && !!siteId && enabled,
  })
}

export function siteExecutionsOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'site-executions',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectSiteExecutionsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function gbHoursOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
  includeChart = true,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'gb-hours',
        usageOverviewQueryScope(includeBreakdown, includeChart),
        'project',
        projectId,
        rangeKeyPart,
        includeChart ? interval : null,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectGbHoursOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown, includeChart },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function functionGbHoursOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'function-gb-hours',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectFunctionGbHoursOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function functionGbHoursForFunctionChartQueryOptions(
  projectId: string | null | undefined,
  functionId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return queryOptions({
    queryKey: [
      'usage-events',
      'function-gb-hours',
      'chart',
      'project',
      projectId,
      'function',
      functionId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectFunctionGbHoursOverview(projectId!, getBounds(), interval, {
        resourceId: functionId!,
        resourceType: 'function',
        includeBreakdown: false,
      }),
    enabled: !!projectId && !!functionId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId && functionId ? 5 * 60 * 1000 : 0,
  })
}

export function useFunctionGbHoursForFunctionChart(
  projectId: string | null | undefined,
  functionId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useQuery({
    ...functionGbHoursForFunctionChartQueryOptions(
      projectId,
      functionId,
      dateRange,
      interval,
    ),
    enabled: !!projectId && !!functionId && enabled,
  })
}

/**
 * Per-site GB-hours for site overview tiles (last 24h / rolling range).
 * Scopes usage.listEvents to a single site via resourceId + resourceType.
 */
export function siteGbHoursForSiteChartQueryOptions(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return queryOptions({
    queryKey: [
      'usage-events',
      'site-gb-hours',
      'chart',
      'project',
      projectId,
      'site',
      siteId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectSiteGbHoursOverview(projectId!, getBounds(), interval, {
        resourceId: siteId!,
        resourceType: 'site',
        includeBreakdown: false,
      }),
    enabled: !!projectId && !!siteId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId && siteId ? 5 * 60 * 1000 : 0,
  })
}

export function useSiteGbHoursForSiteChart(
  projectId: string | null | undefined,
  siteId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useQuery({
    ...siteGbHoursForSiteChartQueryOptions(
      projectId,
      siteId,
      dateRange,
      interval,
    ),
    enabled: !!projectId && !!siteId && enabled,
  })
}

/**
 * Per-resource HTTP requests for site/function overview tiles.
 * Scopes network.requests via resourceId + resourceType.
 */
export function requestsForResourceChartQueryOptions(
  projectId: string | null | undefined,
  resourceId: string | null | undefined,
  resourceType: 'site' | 'function',
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return queryOptions({
    queryKey: [
      'usage-events',
      'requests',
      'chart',
      'project',
      projectId,
      resourceType,
      resourceId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectRequestsOverview(projectId!, getBounds(), interval, {
        resourceId: resourceId!,
        resourceType,
        includeBreakdown: false,
      }),
    enabled: !!projectId && !!resourceId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId && resourceId ? 5 * 60 * 1000 : 0,
  })
}

export function useRequestsForResourceChart(
  projectId: string | null | undefined,
  resourceId: string | null | undefined,
  resourceType: 'site' | 'function',
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useQuery({
    ...requestsForResourceChartQueryOptions(
      projectId,
      resourceId,
      resourceType,
      dateRange,
      interval,
    ),
    enabled: !!projectId && !!resourceId && enabled,
  })
}

/**
 * Per-resource bandwidth for site/function overview cards.
 * Scopes network.inbound + network.outbound via resourceId + resourceType.
 */
export function bandwidthForResourceChartQueryOptions(
  projectId: string | null | undefined,
  resourceId: string | null | undefined,
  resourceType: 'site' | 'function',
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange)

  return queryOptions({
    queryKey: [
      'usage-events',
      'bandwidth',
      'chart',
      'project',
      projectId,
      resourceType,
      resourceId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectBandwidthOverview(projectId!, getBounds(), interval, {
        resourceId: resourceId!,
        resourceType,
        includeBreakdown: false,
      }),
    enabled: !!projectId && !!resourceId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId && resourceId ? 5 * 60 * 1000 : 0,
  })
}

export function useBandwidthForResourceChart(
  projectId: string | null | undefined,
  resourceId: string | null | undefined,
  resourceType: 'site' | 'function',
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useQuery({
    ...bandwidthForResourceChartQueryOptions(
      projectId,
      resourceId,
      resourceType,
      dateRange,
      interval,
    ),
    enabled: !!projectId && !!resourceId && enabled,
  })
}

export function siteGbHoursOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'site-gb-hours',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectSiteGbHoursOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function videoGbHoursOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'video-gb-hours',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectVideoGbHoursOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function sandboxGbHoursOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'sandbox-gb-hours',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectSandboxGbHoursOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function storageOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'storage',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectStorageOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function overviewStorageOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'storage',
        'overview',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectOverviewStorageOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/** Org project list sparklines - chart only, no breakdown dimensions payload in query key. */
export function requestsChartOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'requests',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRequestsChartOverview(
        projectId!,
        getBounds(),
        interval,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/** @deprecated Use bandwidthOverviewQueryOptions */
export function bandwidthChartOverviewQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return bandwidthOverviewQueryOptions(projectId, dateRange, interval)
}

/** @deprecated Use bandwidthOverviewQueryOptions */
export function bandwidthTopConsumersQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return {
    ...bandwidthOverviewQueryOptions(projectId, dateRange, interval),
    enabled: !!projectId && enabled,
  }
}

/** @deprecated Use requestsOverviewQueryOptions */
export function requestsTopEndpointsQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return {
    ...requestsOverviewQueryOptions(projectId, dateRange, interval),
    enabled: !!projectId && enabled,
  }
}

export function useProjectBandwidthOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  logRetentionHoursOverride?: number,
  includeChart = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries(
    'events',
    logRetentionHoursOverride,
  )

  const queryClient = useQueryClient()

  return useQuery({
    ...bandwidthOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
      includeChart,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    // Breakdown-only: show the list's skeleton, never a stale or empty list.
    placeholderData: includeChart
      ? usageOverviewPlaceholderData<ProjectBandwidthOverview>(
          queryClient,
          projectId,
          bandwidthOverviewQueryOptions(
            projectId,
            dateRange,
            interval,
            !includeBreakdown,
            filterQueries,
            logRetentionHours,
            dateRangePresetId,
          ).queryKey,
        )
      : undefined,
  })
}

export function useProjectRequestsOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  logRetentionHoursOverride?: number,
  includeChart = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries(
    'events',
    logRetentionHoursOverride,
  )

  const queryClient = useQueryClient()

  return useQuery({
    ...requestsOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
      includeChart,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    // Breakdown-only: show the list's skeleton, never a stale or empty list.
    placeholderData: includeChart
      ? usageOverviewPlaceholderData<ProjectRequestsOverview>(
          queryClient,
          projectId,
          requestsOverviewQueryOptions(
            projectId,
            dateRange,
            interval,
            !includeBreakdown,
            filterQueries,
            logRetentionHours,
            dateRangePresetId,
          ).queryKey,
        )
      : undefined,
  })
}

export function useProjectExecutionsOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  logRetentionHoursOverride?: number,
  includeChart = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries(
    'events',
    logRetentionHoursOverride,
  )

  const queryClient = useQueryClient()

  return useQuery({
    ...executionsOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
      includeChart,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    // Breakdown-only: show the list's skeleton, never a stale or empty list.
    placeholderData: includeChart
      ? usageOverviewPlaceholderData<ProjectExecutionsOverview>(
          queryClient,
          projectId,
          executionsOverviewQueryOptions(
            projectId,
            dateRange,
            interval,
            !includeBreakdown,
            filterQueries,
            logRetentionHours,
            dateRangePresetId,
          ).queryKey,
        )
      : undefined,
  })
}

export function useProjectFunctionExecutionsOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  const queryClient = useQueryClient()

  return useQuery({
    ...functionExecutionsOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectExecutionsOverview>(
      queryClient,
      projectId,
      functionExecutionsOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

export function useProjectSiteExecutionsOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  const queryClient = useQueryClient()

  return useQuery({
    ...siteExecutionsOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectExecutionsOverview>(
      queryClient,
      projectId,
      siteExecutionsOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

export function useProjectGbHoursOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  logRetentionHoursOverride?: number,
  includeChart = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries(
    'events',
    logRetentionHoursOverride,
  )

  const queryClient = useQueryClient()

  return useQuery({
    ...gbHoursOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
      includeChart,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    // Breakdown-only: show the list's skeleton, never a stale or empty list.
    placeholderData: includeChart
      ? usageOverviewPlaceholderData<ProjectGbHoursOverview>(
          queryClient,
          projectId,
          gbHoursOverviewQueryOptions(
            projectId,
            dateRange,
            interval,
            !includeBreakdown,
            filterQueries,
            logRetentionHours,
            dateRangePresetId,
          ).queryKey,
        )
      : undefined,
  })
}

export function useProjectFunctionGbHoursOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  const queryClient = useQueryClient()

  return useQuery({
    ...functionGbHoursOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectGbHoursOverview>(
      queryClient,
      projectId,
      functionGbHoursOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

export function useProjectSiteGbHoursOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  const queryClient = useQueryClient()

  return useQuery({
    ...siteGbHoursOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectGbHoursOverview>(
      queryClient,
      projectId,
      siteGbHoursOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

/** Video encode GB-hours (`executions.mbSeconds` with `service=videos`). */
export function useProjectVideoGbHoursOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  const queryClient = useQueryClient()

  return useQuery({
    ...videoGbHoursOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectGbHoursOverview>(
      queryClient,
      projectId,
      videoGbHoursOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

/** Sandbox run time GB-hours (`sandboxes.mbSeconds`). */
export function useProjectSandboxGbHoursOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  const queryClient = useQueryClient()

  return useQuery({
    ...sandboxGbHoursOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectGbHoursOverview>(
      queryClient,
      projectId,
      sandboxGbHoursOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

export function useProjectStorageOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  const queryClient = useQueryClient()

  return useQuery({
    ...storageOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData: usageOverviewPlaceholderData<ProjectStorageOverview>(
      queryClient,
      projectId,
      storageOverviewQueryOptions(
        projectId,
        dateRange,
        interval,
        !includeBreakdown,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ).queryKey,
    ),
  })
}

export function useProjectOverviewStorageOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  logRetentionHoursOverride?: number,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries(
    'gauges',
    logRetentionHoursOverride,
  )

  const queryClient = useQueryClient()

  return useQuery({
    ...overviewStorageOverviewQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData:
      usageOverviewPlaceholderData<ProjectOverviewStorageOverview>(
        queryClient,
        projectId,
        overviewStorageOverviewQueryOptions(
          projectId,
          dateRange,
          interval,
          !includeBreakdown,
          filterQueries,
          logRetentionHours,
      dateRangePresetId,
        ).queryKey,
      ),
  })
}

function storageResourceTypeUsageQueryOptions(
  breakdownType: StorageBreakdownType,
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'storage',
        breakdownType,
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectStorageResourceTypeUsageOverview(
        projectId!,
        getBounds(),
        breakdownType,
        interval,
        mergeUsageFetchOptions(
          { includeBreakdown },
          filterQueries,
          logRetentionHours,
        ),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function imageTransformationsUsageQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'storage',
        'image-transformations',
        usageOverviewQueryScope(includeBreakdown),
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectImageTransformationsUsageOverview(
        projectId!,
        getBounds(),
        interval,
        { includeBreakdown },
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/** Unified storage gauge scoped to one resource family (buckets, databases, …). */
export function useProjectStorageResourceTypeUsage(
  breakdownType: StorageBreakdownType,
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  const queryClient = useQueryClient()

  return useQuery({
    ...storageResourceTypeUsageQueryOptions(
      breakdownType,
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData:
      usageOverviewPlaceholderData<StorageResourceTypeUsageOverview>(
        queryClient,
        projectId,
        storageResourceTypeUsageQueryOptions(
          breakdownType,
          projectId,
          dateRange,
          interval,
          !includeBreakdown,
          filterQueries,
          logRetentionHours,
      dateRangePresetId,
        ).queryKey,
      ),
  })
}

export function useProjectImageTransformationsUsage(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  includeBreakdown = true,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  const queryClient = useQueryClient()

  return useQuery({
    ...imageTransformationsUsageQueryOptions(
      projectId,
      dateRange,
      interval,
      includeBreakdown,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
    placeholderData:
      usageOverviewPlaceholderData<StorageImageTransformationsOverview>(
        queryClient,
        projectId,
        imageTransformationsUsageQueryOptions(
          projectId,
          dateRange,
          interval,
          !includeBreakdown,
        ).queryKey,
      ),
  })
}

export function storageBreakdownResourcesQueryOptions(
  projectId: string | null | undefined,
  resourceIds: string[],
) {
  const normalizedIds = normalizeStorageBreakdownResourceIds(resourceIds)

  return queryOptions({
    queryKey: [
      'usage-breakdown',
      'storage-resources',
      'project',
      projectId,
      normalizedIds.join(','),
    ],
    queryFn: () => fetchStorageBreakdownResources(projectId!, normalizedIds),
    enabled: !!projectId && normalizedIds.length > 0,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    meta: {
      skipInitialLoader: true,
    },
  })
}

export function useStorageBreakdownResources(
  projectId: string | null | undefined,
  resourceIds: string[],
  enabled = true,
) {
  const normalizedIds = useMemo(
    () => normalizeStorageBreakdownResourceIds(resourceIds),
    [resourceIds],
  )

  return useQuery({
    ...storageBreakdownResourcesQueryOptions(projectId, normalizedIds),
    enabled: enabled && !!projectId && normalizedIds.length > 0,
  })
}

/** Refetch all storage usage charts for a project. */
export function refetchProjectStorageUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      ((query.queryKey[0] === 'usage-gauges' &&
        query.queryKey[1] === 'storage') ||
        (query.queryKey[0] === 'usage-breakdown' &&
          query.queryKey[1] === 'storage-resources')),
  })
}

export function computeBreakdownResourcesQueryOptions(
  projectId: string | null | undefined,
  resourceIds: string[],
) {
  const normalizedIds = normalizeComputeBreakdownResourceIds(resourceIds)

  return queryOptions({
    queryKey: [
      'usage-breakdown',
      'compute-resources',
      'project',
      projectId,
      normalizedIds.join(','),
    ],
    queryFn: () => fetchComputeBreakdownResources(projectId!, normalizedIds),
    enabled: !!projectId && normalizedIds.length > 0,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    meta: {
      skipInitialLoader: true,
    },
  })
}

/** Resolve executions / GB-hours breakdown IDs to function and site names (background). */
export function useComputeBreakdownResources(
  projectId: string | null | undefined,
  resourceIds: string[],
  enabled = true,
) {
  const normalizedIds = useMemo(
    () => normalizeComputeBreakdownResourceIds(resourceIds),
    [resourceIds],
  )

  return useQuery({
    ...computeBreakdownResourcesQueryOptions(projectId, normalizedIds),
    enabled: enabled && !!projectId && normalizedIds.length > 0,
  })
}

/**
 * Resolve mixed usage breakdown rows to functions, sites, databases, and buckets.
 *
 * Pass breakdown *items* (with resourceType) so IDs are partitioned before each
 * typed lookup applies its own limit. A flat ID list truncates later families.
 */
export function useUsageResourceBreakdownLookups(
  projectId: string | null | undefined,
  items: UsageBreakdownItem[],
  enabled = true,
) {
  const partitioned = useMemo(
    () => partitionUsageBreakdownResourceIds(items),
    [items],
  )

  const computeIds = useMemo(
    () => [...partitioned.computeIds, ...partitioned.unknownIds],
    [partitioned.computeIds, partitioned.unknownIds],
  )
  const databaseIds = useMemo(
    () => [...partitioned.databaseIds, ...partitioned.unknownIds],
    [partitioned.databaseIds, partitioned.unknownIds],
  )
  const bucketIds = useMemo(
    () => [...partitioned.bucketIds, ...partitioned.unknownIds],
    [partitioned.bucketIds, partitioned.unknownIds],
  )
  const tableIds = useMemo(
    () => [...partitioned.tableIds, ...partitioned.unknownIds],
    [partitioned.tableIds, partitioned.unknownIds],
  )

  const shouldFetch = enabled && !!projectId && items.length > 0
  const computeEnabled = shouldFetch && computeIds.length > 0
  const databaseEnabled = shouldFetch && databaseIds.length > 0
  const storageEnabled = shouldFetch && bucketIds.length > 0
  const tableEnabled = shouldFetch && tableIds.length > 0

  const { data: computeData, isPending: computePending } =
    useComputeBreakdownResources(projectId, computeIds, computeEnabled)
  const { data: databaseData, isPending: databasePending } =
    useDatabaseBreakdownResources(projectId, databaseIds, databaseEnabled)
  const { data: storageData, isPending: storagePending } =
    useStorageBreakdownResources(projectId, bucketIds, storageEnabled)
  const { data: tableData, isPending: tablePending } = useTableBreakdownResources(
    projectId,
    tableIds,
    tableEnabled,
  )

  const isResolvingResourceNames =
    (computeEnabled && computePending) ||
    (databaseEnabled && databasePending) ||
    (storageEnabled && storagePending) ||
    (tableEnabled && tablePending)

  return {
    computeLookup: computeData?.resources,
    databaseLookup: databaseData?.resources,
    storageLookup: storageData?.resources,
    tableLookup: tableData?.resources,
    isResolvingResourceNames,
    resourceNamesResolved: !isResolvingResourceNames,
  }
}

/** @deprecated Use useProjectBandwidthOverview */
export function useProjectBandwidthChartOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectBandwidthOverview(projectId, dateRange, true, interval)
}

/** @deprecated Use useProjectBandwidthOverview */
export function useProjectBandwidthTopConsumers(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectBandwidthOverview(projectId, dateRange, enabled, interval)
}

/** Chart-only requests query (no dimension breakdown). */
export function requestsChartOnlyQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  return requestsChartOverviewQueryOptions(
    projectId,
    dateRange,
    interval,
    filterQueries,
    logRetentionHours,
      dateRangePresetId,
  )
}

export function requestsBreakdownQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'requests',
        'breakdown',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRequestsBreakdown(
        projectId!,
        getBounds(),
        dimension,
        OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function requestsBreakdownDrawerQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'requests',
        'breakdown',
        'drawer',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRequestsBreakdown(
        projectId!,
        getBounds(),
        dimension,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectRequestsBreakdownDrawer(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension | null | undefined,
  enabled = true,
) {
  const { filterQueries } = useUsageSectionFilterQueries()

  return useQuery({
    ...requestsBreakdownDrawerQueryOptions(
      projectId,
      dateRange,
      dimension ?? 'path',
      filterQueries,
    ),
    enabled: enabled && !!projectId && !!dimension,
  })
}

export function useProjectRequestsChartOnly(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...requestsChartOnlyQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export type RequestsBreakdownQueryEntry = {
  section: RequestsBreakdownSection
  isLoading: boolean
  isError: boolean
  error: unknown
  items: UsageBreakdownItem[]
}

/** Re-exported for firewall/usage breakdown gating (self-hosted vs premium geo). */
export { PREMIUM_GEO_REQUEST_DIMENSIONS }

/**
 * A premium geo breakdown is sent only when the project has the add-on
 * (`premiumGeo` on). Off, it is reported as the API's `addon_not_found` without
 * the request, so the card shows the Premium Geo DB curtain; pending, it waits.
 */
function isPremiumGeoSectionHeld(
  dimension: string,
  premiumGeo: PremiumGeoState,
): boolean {
  return PREMIUM_GEO_REQUEST_DIMENSIONS.has(dimension) && premiumGeo !== 'on'
}

function premiumGeoRequiredEntry<TSection>(section: TSection) {
  return {
    section,
    isLoading: false,
    isError: true,
    error: new PremiumGeoRequiredError(),
    items: [] as UsageBreakdownItem[],
  }
}

/** Fetches all request breakdown dimensions in parallel. */
export function useProjectRequestsBreakdowns(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  allowCity = true,
  premiumGeo: PremiumGeoState = 'on',
): RequestsBreakdownQueryEntry[] {
  const { filterQueries, logRetentionHours, dateRangePresetId } =
    useUsageSectionFilterQueries()
  const sections = useMemo(
    () =>
      REQUESTS_BREAKDOWN_SECTIONS.filter(
        (section) =>
          allowCity || !PREMIUM_GEO_REQUEST_DIMENSIONS.has(section.dimension),
      ),
    [allowCity],
  )

  const queries = useQueries({
    queries: sections.map((section) => ({
      ...requestsBreakdownQueryOptions(
        projectId,
        dateRange,
        section.dimension,
        filterQueries,
        logRetentionHours,
      dateRangePresetId,
      ),
      enabled:
        enabled &&
        !!projectId &&
        !isPremiumGeoSectionHeld(section.dimension, premiumGeo),
    })),
  })

  return useMemo(
    () =>
      sections.map((section, index) => {
        if (
          premiumGeo === 'off' &&
          PREMIUM_GEO_REQUEST_DIMENSIONS.has(section.dimension)
        ) {
          return premiumGeoRequiredEntry(section)
        }
        const query = queries[index]
        return {
          section,
          isLoading: query.isPending && !query.data && !query.isError,
          isError: query.isError,
          error: query.error,
          items: query.data ?? [],
        }
      }),
    [queries, sections, premiumGeo],
  )
}

/** Refetch all requests usage queries for a project (chart + breakdowns). */
export function refetchProjectRequestsUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey[0] === 'usage-events' &&
      query.queryKey[1] === 'requests' &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId),
  })
}

export function bandwidthChartOnlyQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  return bandwidthOverviewQueryOptions(
    projectId,
    dateRange,
    interval,
    false,
    filterQueries,
    logRetentionHours,
      dateRangePresetId,
  )
}

export function useProjectBandwidthChartOnly(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...bandwidthChartOnlyQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function bandwidthBreakdownQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'bandwidth',
        'breakdown',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectBandwidthBreakdown(
        projectId!,
        getBounds(),
        dimension,
        OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function bandwidthBreakdownDrawerQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'bandwidth',
        'breakdown',
        'drawer',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectBandwidthBreakdown(
        projectId!,
        getBounds(),
        dimension,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectBandwidthBreakdownDrawer(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension | null | undefined,
  enabled = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...bandwidthBreakdownDrawerQueryOptions(
      projectId,
      dateRange,
      dimension ?? 'path',
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled:
      enabled && !!projectId && !!dimension && usageLogRetentionReady,
  })
}

export type BandwidthBreakdownQueryEntry = {
  section: BandwidthBreakdownSection
  isLoading: boolean
  isError: boolean
  error: unknown
  items: UsageBreakdownItem[]
}

/** Fetches all bandwidth breakdown dimensions in parallel. */
export function useProjectBandwidthBreakdowns(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  allowCity = true,
  premiumGeo: PremiumGeoState = 'on',
): BandwidthBreakdownQueryEntry[] {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()
  const sections = useMemo(
    () =>
      BANDWIDTH_BREAKDOWN_SECTIONS.filter(
        (section) =>
          allowCity || !PREMIUM_GEO_REQUEST_DIMENSIONS.has(section.dimension),
      ),
    [allowCity],
  )

  const queries = useQueries({
    queries: sections.map((section) => ({
      ...bandwidthBreakdownQueryOptions(
        projectId,
        dateRange,
        section.dimension,
        filterQueries,
        logRetentionHours,
        dateRangePresetId,
      ),
      enabled:
        enabled &&
        !!projectId &&
        usageLogRetentionReady &&
        !isPremiumGeoSectionHeld(section.dimension, premiumGeo),
    })),
  })

  return useMemo(
    () =>
      sections.map((section, index) => {
        if (
          premiumGeo === 'off' &&
          PREMIUM_GEO_REQUEST_DIMENSIONS.has(section.dimension)
        ) {
          return premiumGeoRequiredEntry(section)
        }
        const query = queries[index]
        return {
          section,
          isLoading: query.isPending && !query.data && !query.isError,
          isError: query.isError,
          error: query.error,
          items: query.data ?? [],
        }
      }),
    [queries, sections, premiumGeo],
  )
}

/** Refetch all bandwidth usage queries for a project (chart + breakdowns). */
export function refetchProjectBandwidthUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey[0] === 'usage-events' &&
      query.queryKey[1] === 'bandwidth' &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId),
  })
}

/** @deprecated Use useProjectRequestsChartOnly */
export function useProjectRequestsChartOverview(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectRequestsChartOnly(projectId, dateRange, true, interval)
}

/** @deprecated Use useProjectRequestsOverview */
export function useProjectRequestsTopEndpoints(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectRequestsOverview(projectId, dateRange, enabled, interval)
}

/** Last 24 hours - matches project overview usage charts. */
export function getProjectListRequestsChartDateRange(): DateRange {
  return getStableUsageChartDateRange()
}

export type ProjectListRequestsUsageEntry = {
  isLoading: boolean
  isError: boolean
  data: ProjectRequestsChartOverview | undefined
  /** `data` is the line from the last visit; the fresh one is still loading. */
  isRefreshing?: boolean
  /** Skip fetch / show unavailable UI (e.g. org budget-locked projects). */
  unavailable?: boolean
}

/**
 * Fetches request usage chart data for many projects in parallel (org project cards).
 * Interval follows the org plan (`usageLogsIntervals`) so restricted plans still get totals.
 */
export function useProjectListRequestsUsage(
  projectIds: string[],
  enabled: boolean,
  plan?: UsageChartIntervalPlan,
): Map<string, ProjectListRequestsUsageEntry> {
  const dateRange = useMemo(() => getProjectListRequestsChartDateRange(), [])
  const chartInterval = useMemo(
    () =>
      resolveUsageChartInterval(
        DEFAULT_USAGE_CHART_INTERVAL,
        dateRange,
        plan,
      ),
    [dateRange, plan],
  )
  const uniqueIds = useMemo(
    () => [...new Set(projectIds.filter(Boolean))],
    [projectIds],
  )

  const queries = useQueries({
    queries: uniqueIds.map((projectId) => {
      const options = requestsChartOverviewQueryOptions(
        projectId,
        dateRange,
        chartInterval,
      )
      const keepPrevious =
        keepPreviousUsageChartDataForProject<ProjectRequestsChartOverview>(
          projectId,
        )
      return {
        ...options,
        enabled: enabled && !!projectId,
        // Far regions answer seconds after the list paints: show the line
        // this browser had last time until the fresh one arrives.
        placeholderData: enabled
          ? (
              previousData: ProjectRequestsChartOverview | undefined,
              previousQuery: Query<ProjectRequestsChartOverview> | undefined,
            ) =>
              keepPrevious(previousData, previousQuery) ??
              readProjectListRequests(projectId)
          : undefined,
      }
    }),
  })

  useEffect(() => {
    writeProjectListRequests(
      uniqueIds.flatMap((projectId, index) => {
        const query = queries[index]
        if (!query?.isSuccess || query.isPlaceholderData) return []
        return [{ projectId, data: query.data, savedAt: query.dataUpdatedAt }]
      }),
    )
  }, [uniqueIds, queries])

  return useMemo(() => {
    const map = new Map<string, ProjectListRequestsUsageEntry>()
    uniqueIds.forEach((projectId, index) => {
      const query = queries[index]
      map.set(projectId, {
        isLoading: query.isPending && !query.data && !query.isError,
        isError: query.isError,
        data: query.data,
        isRefreshing: query.isPlaceholderData,
      })
    })
    return map
  }, [uniqueIds, queries])
}

/** Prefetch org project-list request sparklines without blocking first paint. */
export function prefetchProjectListRequestsUsage(
  queryClient: QueryClient,
  projectIds: string[],
  plan?: UsageChartIntervalPlan,
): void {
  const dateRange = getProjectListRequestsChartDateRange()
  const chartInterval = resolveUsageChartInterval(
    DEFAULT_USAGE_CHART_INTERVAL,
    dateRange,
    plan,
  )
  const uniqueIds = [...new Set(projectIds.filter(Boolean))]
  for (const projectId of uniqueIds) {
    void queryClient
      .prefetchQuery(
        requestsChartOverviewQueryOptions(
          projectId,
          dateRange,
          chartInterval,
        ),
      )
      .catch(() => {})
  }
}

function databaseReadsChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'databases',
        'reads',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseReadsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function databaseWritesChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'databases',
        'writes',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseWritesOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function databaseCollectionsChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'databases',
        'collections',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseCollectionsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function databaseDocumentsChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'databases',
        'documents',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseDocumentsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectDatabaseReadsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...databaseReadsChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectDatabaseWritesChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...databaseWritesChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectDatabaseCollectionsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...databaseCollectionsChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectDatabaseDocumentsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...databaseDocumentsChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

function databaseReadsBreakdownQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'databases',
        'reads',
        'breakdown',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseReadsBreakdown(
        projectId!,
        getBounds(),
        dimension,
        OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT,
        usageBreakdownQueries(filterQueries),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function databaseWritesBreakdownQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'databases',
        'writes',
        'breakdown',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseWritesBreakdown(
        projectId!,
        getBounds(),
        dimension,
        OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT,
        usageBreakdownQueries(filterQueries),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function databaseReadsBreakdownDrawerQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'databases',
        'reads',
        'breakdown',
        'drawer',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseReadsBreakdown(
        projectId!,
        getBounds(),
        dimension,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
        usageBreakdownQueries(filterQueries),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function databaseWritesBreakdownDrawerQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'databases',
        'writes',
        'breakdown',
        'drawer',
        'project',
        projectId,
        dimension,
        rangeKeyPart,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectDatabaseWritesBreakdown(
        projectId!,
        getBounds(),
        dimension,
        USAGE_BREAKDOWN_DRAWER_LIMIT,
        usageBreakdownQueries(filterQueries),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectDatabaseReadsBreakdownDrawer(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension | null | undefined,
  enabled = true,
) {
  const { filterQueries } = useUsageSectionFilterQueries()

  return useQuery({
    ...databaseReadsBreakdownDrawerQueryOptions(
      projectId,
      dateRange,
      dimension ?? 'resource',
      filterQueries,
    ),
    enabled: enabled && !!projectId && !!dimension,
  })
}

export function useProjectDatabaseWritesBreakdownDrawer(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  dimension: UsageEventBreakdownDimension | null | undefined,
  enabled = true,
) {
  const { filterQueries } = useUsageSectionFilterQueries()

  return useQuery({
    ...databaseWritesBreakdownDrawerQueryOptions(
      projectId,
      dateRange,
      dimension ?? 'resource',
      filterQueries,
    ),
    enabled: enabled && !!projectId && !!dimension,
  })
}

export type DatabaseReadsBreakdownQueryEntry = {
  section: DatabaseOperationsBreakdownSection
  isLoading: boolean
  isError: boolean
  error: unknown
  items: UsageBreakdownItem[]
}

export function useProjectDatabaseReadsBreakdowns(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
): DatabaseReadsBreakdownQueryEntry[] {
  const { filterQueries } = useUsageSectionFilterQueries()

  const queries = useQueries({
    queries: DATABASE_OPERATIONS_BREAKDOWN_SECTIONS.map((section) => ({
      ...databaseReadsBreakdownQueryOptions(
        projectId,
        dateRange,
        section.dimension,
        filterQueries,
      ),
      enabled: enabled && !!projectId,
    })),
  })

  return useMemo(
    () =>
      DATABASE_OPERATIONS_BREAKDOWN_SECTIONS.map((section, index) => {
        const query = queries[index]
        return {
          section,
          isLoading: query.isPending && !query.data && !query.isError,
          isError: query.isError,
          error: query.error,
          items: query.data ?? [],
        }
      }),
    [queries],
  )
}

export type DatabaseWritesBreakdownQueryEntry = {
  section: DatabaseOperationsBreakdownSection
  isLoading: boolean
  isError: boolean
  error: unknown
  items: UsageBreakdownItem[]
}

export function useProjectDatabaseWritesBreakdowns(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
): DatabaseWritesBreakdownQueryEntry[] {
  const { filterQueries } = useUsageSectionFilterQueries()

  const queries = useQueries({
    queries: DATABASE_OPERATIONS_BREAKDOWN_SECTIONS.map((section) => ({
      ...databaseWritesBreakdownQueryOptions(
        projectId,
        dateRange,
        section.dimension,
        filterQueries,
      ),
      enabled: enabled && !!projectId,
    })),
  })

  return useMemo(
    () =>
      DATABASE_OPERATIONS_BREAKDOWN_SECTIONS.map((section, index) => {
        const query = queries[index]
        return {
          section,
          isLoading: query.isPending && !query.data && !query.isError,
          isError: query.isError,
          error: query.error,
          items: query.data ?? [],
        }
      }),
    [queries],
  )
}

export function databaseBreakdownResourcesQueryOptions(
  projectId: string | null | undefined,
  resourceIds: string[],
) {
  const normalizedIds = normalizeDatabaseBreakdownResourceIds(resourceIds)

  return queryOptions({
    queryKey: [
      'usage-breakdown',
      'database-resources',
      'project',
      projectId,
      normalizedIds.join(','),
    ],
    queryFn: () => fetchDatabaseBreakdownResources(projectId!, normalizedIds),
    enabled: !!projectId && normalizedIds.length > 0,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    meta: {
      skipInitialLoader: true,
    },
  })
}

export function useDatabaseBreakdownResources(
  projectId: string | null | undefined,
  resourceIds: string[],
  enabled = true,
) {
  const normalizedIds = useMemo(
    () => normalizeDatabaseBreakdownResourceIds(resourceIds),
    [resourceIds],
  )

  return useQuery({
    ...databaseBreakdownResourcesQueryOptions(projectId, normalizedIds),
    enabled: enabled && !!projectId && normalizedIds.length > 0,
  })
}

export function tableBreakdownResourcesQueryOptions(
  projectId: string | null | undefined,
  resourceLabels: string[],
) {
  const normalizedLabels = normalizeTableBreakdownResourceLabels(resourceLabels)

  return queryOptions({
    queryKey: [
      'usage-breakdown',
      'table-resources',
      'project',
      projectId,
      normalizedLabels.join(','),
    ],
    queryFn: () => fetchTableBreakdownResources(projectId!, normalizedLabels),
    enabled: !!projectId && normalizedLabels.length > 0,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    meta: {
      skipInitialLoader: true,
    },
  })
}

/** Resolve usage breakdown labels to tables/collections (searches all databases when needed). */
export function useTableBreakdownResources(
  projectId: string | null | undefined,
  resourceLabels: string[],
  enabled = true,
) {
  const normalizedLabels = useMemo(
    () => normalizeTableBreakdownResourceLabels(resourceLabels),
    [resourceLabels],
  )

  return useQuery({
    ...tableBreakdownResourcesQueryOptions(projectId, normalizedLabels),
    enabled: enabled && !!projectId && normalizedLabels.length > 0,
  })
}

/** Refetch all database usage charts for a project (reads, writes, collections, documents). */
export function refetchProjectDatabaseUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      ((query.queryKey[0] === 'usage-events' &&
        query.queryKey[1] === 'databases') ||
        (query.queryKey[0] === 'usage-gauges' &&
          query.queryKey[1] === 'databases') ||
        (query.queryKey[0] === 'usage-breakdown' &&
          query.queryKey[1] === 'database-resources')),
  })
}

function realtimeConnectionsChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'realtime',
        'connections',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRealtimeConnectionsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function realtimeMessagesChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'realtime',
        'messages',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRealtimeMessagesOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function realtimeBandwidthChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'realtime',
        'bandwidth',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRealtimeBandwidthOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectRealtimeConnectionsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...realtimeConnectionsChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectRealtimeMessagesChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...realtimeMessagesChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectRealtimeBandwidthChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...realtimeBandwidthChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Refetch all realtime usage charts for a project. */
export function refetchProjectRealtimeUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      query.queryKey[0] === 'usage-events' &&
      query.queryKey[1] === 'realtime',
  })
}

export function authMauChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
  metric: AuthActiveUsersGaugeMetric = AUTH_MAU_GAUGE_METRIC,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'auth',
        metric,
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAuthMauOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
        metric,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    // Keep the series across range changes, never across periods: a monthly
    // series must not show under the daily title while daily loads.
    placeholderData: (previousData, previousQuery) =>
      previousQuery?.queryKey[2] === metric
        ? keepPreviousUsageChartDataForProject<AuthUsageChartOverview>(
            projectId,
          )(previousData, previousQuery)
        : undefined,
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function authOtpChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'auth',
        'otp',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAuthOtpOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function authEmailChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'auth',
        'email',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAuthEmailOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function authSignupsChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'auth',
        'signups',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAuthSignupsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectAuthMauChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  metric: AuthActiveUsersGaugeMetric = AUTH_MAU_GAUGE_METRIC,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...authMauChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
      metric,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectAuthOtpChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...authOtpChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectAuthEmailChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...authEmailChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectAuthSignupsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...authSignupsChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Refetch all auth usage charts for a project. */
export function refetchProjectAuthUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      ((query.queryKey[0] === 'usage-events' && query.queryKey[1] === 'auth') ||
        (query.queryKey[0] === 'usage-gauges' && query.queryKey[1] === 'auth')),
  })
}

function avatarsScreenshotsChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'avatars',
        'screenshots',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAvatarsScreenshotsOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectAvatarsScreenshotsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...avatarsScreenshotsChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Refetch avatars usage charts for a project. */
export function refetchProjectAvatarsUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      query.queryKey[0] === 'usage-events' &&
      query.queryKey[1] === 'avatars',
  })
}

type MessagingChartKind = 'messages' | 'failed' | 'sms' | 'topics' | 'targets'

const MESSAGING_CHART_FETCHERS: Record<
  MessagingChartKind,
  {
    surface: 'events' | 'gauges'
    fetch: typeof fetchProjectMessagingMessagesOverview
  }
> = {
  messages: { surface: 'events', fetch: fetchProjectMessagingMessagesOverview },
  failed: { surface: 'events', fetch: fetchProjectMessagingFailedOverview },
  sms: { surface: 'events', fetch: fetchProjectMessagingSmsOverview },
  topics: { surface: 'gauges', fetch: fetchProjectMessagingTopicsOverview },
  targets: { surface: 'gauges', fetch: fetchProjectMessagingTargetsOverview },
}

/** One messaging chart: sent, failed or SMS events, or the topics or targets gauge. */
export function messagingChartQueryOptions(
  kind: MessagingChartKind,
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { surface, fetch } = MESSAGING_CHART_FETCHERS[kind]
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        surface === 'gauges' ? 'usage-gauges' : 'usage-events',
        'messaging',
        kind,
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetch(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function useProjectMessagingChart(
  kind: MessagingChartKind,
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled: boolean,
  interval: UsageChartInterval,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries(MESSAGING_CHART_FETCHERS[kind].surface)

  return useQuery({
    ...messagingChartQueryOptions(
      kind,
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Messages delivered (`messages.sent`) over time. */
export function useProjectMessagingMessagesChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectMessagingChart(
    'messages',
    projectId,
    dateRange,
    enabled,
    interval,
  )
}

/** Failed deliveries (`messages.failed`) over time. */
export function useProjectMessagingFailedChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectMessagingChart(
    'failed',
    projectId,
    dateRange,
    enabled,
    interval,
  )
}

export function useProjectMessagingSmsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectMessagingChart('sms', projectId, dateRange, enabled, interval)
}

export function useProjectMessagingTopicsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectMessagingChart(
    'topics',
    projectId,
    dateRange,
    enabled,
    interval,
  )
}

/** Messaging targets (gauge) over time. */
export function useProjectMessagingTargetsChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  return useProjectMessagingChart(
    'targets',
    projectId,
    dateRange,
    enabled,
    interval,
  )
}

/** Delivered and failed totals per channel and per provider service. */
export function messagingDeliveryTotalsQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'messaging',
        'delivery',
        'totals',
        'project',
        projectId,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectMessagingDeliveryTotals(
        projectId!,
        getBounds(),
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectMessagingDeliveryTotals(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries()

  return useQuery({
    ...messagingDeliveryTotalsQueryOptions(
      projectId,
      dateRange,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Messages that delivered to the most targets. */
export function useProjectMessagingTopMessages(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries()
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return useQuery({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'messaging',
        'messages',
        'breakdown',
        'resource',
        'project',
        projectId,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectMessagingTopMessages(
        projectId!,
        getBounds(),
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/**
 * Sent or failed series for one provider service. The worker counts by
 * service, so providers of the same service share these numbers.
 */
export function useProjectMessagingProviderChart(
  projectId: string | null | undefined,
  channel: MessagingChannel | null | undefined,
  provider: string | null | undefined,
  outcome: 'sent' | 'failed',
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { logRetentionHours } = useUsageSectionFilterQueries()
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { logRetentionHours })

  return useQuery({
    queryKey: [
      'usage-events',
      'messaging',
      'provider',
      channel,
      provider,
      outcome,
      'chart',
      'project',
      projectId,
      rangeKeyPart,
      interval,
    ],
    queryFn: () =>
      fetchProjectMessagingProviderOverview(
        projectId!,
        channel!,
        provider!,
        outcome,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, undefined, logRetentionHours),
      ),
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    enabled: !!projectId && !!channel && !!provider && enabled,
  })
}

/** How often a message's numbers refresh while it is still sending. */
const MESSAGE_SENDING_REFETCH_MS = 5000

/**
 * One message's delivered and failed recipients per bucket, around its send.
 * Refreshes while the message is still sending.
 */
export function useProjectMessagingMessageDeliveries(
  projectId: string | null | undefined,
  messageId: string | null | undefined,
  window: MessageDeliveryWindow | null,
  { enabled = true, sending = false }: { enabled?: boolean; sending?: boolean },
) {
  return useQuery({
    queryKey: [
      'usage-events',
      'messaging',
      'message',
      messageId,
      'deliveries',
      'chart',
      'project',
      projectId,
      window?.from.getTime() ?? null,
      window?.to.getTime() ?? null,
      window?.interval ?? null,
    ],
    queryFn: () =>
      fetchProjectMessagingMessageDeliveries(projectId!, messageId!, window!),
    ...usageEventsQueryOptionsBase,
    refetchInterval: sending ? MESSAGE_SENDING_REFETCH_MS : false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    enabled: !!projectId && !!messageId && !!window && enabled,
  })
}

/**
 * Everything one message delivered and missed, split by provider service.
 * The range runs to now at each fetch, so a message still sending keeps
 * counting.
 */
export function useProjectMessagingMessageTotals(
  projectId: string | null | undefined,
  message:
    | Pick<Models.Message, '$id' | '$createdAt' | 'deliveredAt' | 'providerType'>
    | null
    | undefined,
  logRetentionHours: number,
  { enabled = true, sending = false }: { enabled?: boolean; sending?: boolean },
) {
  const channel =
    message && isMessagingChannel(message.providerType)
      ? message.providerType
      : null

  return useQuery({
    queryKey: [
      'usage-events',
      'messaging',
      'message',
      message?.$id,
      'totals',
      'project',
      projectId,
      message?.$createdAt ?? null,
      message?.deliveredAt ?? null,
      logRetentionHours,
    ],
    queryFn: () =>
      fetchProjectMessagingMessageTotals(
        projectId!,
        message!.$id,
        channel!,
        getMessageDeliveryTotalsRange(message!, Date.now()),
        logRetentionHours,
      ),
    ...usageEventsQueryOptionsBase,
    refetchInterval: sending ? MESSAGE_SENDING_REFETCH_MS : false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    enabled: !!projectId && !!message && !!channel && enabled,
  })
}

/** Refetch messaging usage charts for a project. */
export function refetchProjectMessagingUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      ((query.queryKey[0] === 'usage-events' &&
        query.queryKey[1] === 'messaging') ||
        (query.queryKey[0] === 'usage-gauges' &&
          query.queryKey[1] === 'messaging')),
  })
}

function webhooksEventsSentChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'webhooks',
        'events-sent',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectWebhooksEventsSentOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function webhooksEventsFailedChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'webhooks',
        'events-failed',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectWebhooksEventsFailedOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function webhooksCountChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'webhooks',
        'count',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectWebhooksCountOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectWebhooksEventsSentChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...webhooksEventsSentChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectWebhooksEventsFailedChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...webhooksEventsFailedChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectWebhooksCountChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...webhooksCountChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Refetch webhooks usage charts for a project. */
export function refetchProjectWebhooksUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      ((query.queryKey[0] === 'usage-events' &&
        query.queryKey[1] === 'webhooks') ||
        (query.queryKey[0] === 'usage-gauges' &&
          query.queryKey[1] === 'webhooks')),
  })
}

function appsChartQueryOptions(
  chart: 'installs' | 'count',
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
  appId?: string,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'apps',
        chart,
        'chart',
        'project',
        projectId,
        appId ?? null,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () => {
      const options = mergeUsageFetchOptions(
        undefined,
        filterQueries,
        logRetentionHours,
      )
      return chart === 'installs'
        ? fetchProjectAppsInstallsOverview(
            projectId!,
            getBounds(),
            interval,
            options,
            appId,
          )
        : fetchProjectAppsCountOverview(
            projectId!,
            getBounds(),
            interval,
            options,
          )
    },
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function useProjectAppsChart(
  chart: 'installs' | 'count',
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  appId?: string,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...appsChartQueryOptions(
      chart,
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
      appId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Refetch apps usage charts for a project. */
export function refetchProjectAppsUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      query.queryKey[0] === 'usage-gauges' &&
      query.queryKey[1] === 'apps',
  })
}

function videosTrafficChartQueryOptions(
  projectId: string | null | undefined,
  metric: VideosTrafficEventMetric,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'videos',
        metric,
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectVideosTrafficOverview(
        projectId!,
        metric,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function videosTrafficBreakdownQueryOptions(
  projectId: string | null | undefined,
  metric: VideosTrafficEventMetric,
  dimension: VideosTrafficBreakdownDimension,
  dateRange: DateRange | undefined,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'videos',
        metric,
        'breakdown',
        dimension,
        'project',
        projectId,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectVideosTrafficBreakdown(
        projectId!,
        metric,
        getBounds(),
        dimension,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function renditionsChartQueryOptions(
  projectId: string | null | undefined,
  metric: VideosRenditionsEventMetric,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'videos',
        metric,
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectRenditionsOverview(
        projectId!,
        metric,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

function videosCountChartQueryOptions(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  filterQueries?: UsageFilterQueries,
  logRetentionHours?: number,
  dateRangePresetId?: string | null,
) {
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return queryOptions({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-gauges',
        'videos',
        'count',
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectVideosCountOverview(
        projectId!,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    enabled: !!projectId,
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/** Videos API bandwidth (`network.outbound`) or requests over time. */
export function useProjectVideosTrafficChart(
  projectId: string | null | undefined,
  metric: VideosTrafficEventMetric,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...videosTrafficChartQueryOptions(
      projectId,
      metric,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Top videos, countries, or endpoints for Videos API traffic. */
export function useProjectVideosTrafficBreakdown(
  projectId: string | null | undefined,
  metric: VideosTrafficEventMetric,
  dimension: VideosTrafficBreakdownDimension,
  dateRange: DateRange | undefined,
  enabled = true,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...videosTrafficBreakdownQueryOptions(
      projectId,
      metric,
      dimension,
      dateRange,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Encoded (`renditions.success`) or failed renditions over time. */
export function useProjectRenditionsChart(
  projectId: string | null | undefined,
  metric: VideosRenditionsEventMetric,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const { filterQueries, logRetentionHours, dateRangePresetId, usageLogRetentionReady } = useUsageSectionFilterQueries()

  return useQuery({
    ...renditionsChartQueryOptions(
      projectId,
      metric,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

export function useProjectVideosCountChart(
  projectId: string | null | undefined,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries('gauges')

  return useQuery({
    ...videosCountChartQueryOptions(
      projectId,
      dateRange,
      interval,
      filterQueries,
      logRetentionHours,
      dateRangePresetId,
    ),
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/**
 * Refetch the Videos usage page: traffic, renditions, and the video count,
 * plus the encode compute and storage cards it shares with other pages.
 */
export function refetchProjectVideosUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      (((query.queryKey[0] === 'usage-events' ||
        query.queryKey[0] === 'usage-gauges') &&
        query.queryKey[1] === 'videos') ||
        (query.queryKey[0] === 'usage-events' &&
          query.queryKey[1] === 'video-gb-hours') ||
        (query.queryKey[0] === 'usage-gauges' &&
          query.queryKey[1] === 'storage' &&
          query.queryKey[2] === 'videos')),
  })
}

/** One AI metric over time: requests, input, cached input or output tokens. */
export function useProjectAIUsageChart(
  projectId: string | null | undefined,
  metric: AIUsageEventMetric,
  dateRange: DateRange | undefined,
  enabled = true,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries()
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return useQuery({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'ai',
        metric,
        'chart',
        'project',
        projectId,
        rangeKeyPart,
        interval,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAIUsageOverview(
        projectId!,
        metric,
        getBounds(),
        interval,
        mergeUsageFetchOptions(undefined, filterQueries, logRetentionHours),
      ),
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Top statuses or models for one AI metric. */
export function useProjectAIUsageBreakdown(
  projectId: string | null | undefined,
  metric: AIUsageEventMetric,
  dimension: AIUsageBreakdownDimension,
  dateRange: DateRange | undefined,
  enabled = true,
) {
  const {
    filterQueries,
    logRetentionHours,
    dateRangePresetId,
    usageLogRetentionReady,
  } = useUsageSectionFilterQueries()
  const { rangeKeyPart, getBounds, refetchOnMountRolling } =
    normalizeDateRangeKey(dateRange, { dateRangePresetId, logRetentionHours })

  return useQuery({
    queryKey: appendUsageFiltersToQueryKey(
      [
        'usage-events',
        'ai',
        metric,
        'breakdown',
        dimension,
        'project',
        projectId,
        rangeKeyPart,
      ],
      filterQueries,
    ),
    queryFn: () =>
      fetchProjectAIUsageBreakdown(
        projectId!,
        metric,
        getBounds(),
        dimension,
        usageBreakdownQueries(filterQueries),
        logRetentionHours,
      ),
    ...usageEventsQueryOptionsBase,
    placeholderData: keepPreviousUsageChartDataForProject(projectId),
    refetchOnMount: refetchOnMountRolling
      ? true
      : usageEventsQueryOptionsBase.refetchOnMount,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
    enabled: !!projectId && enabled && usageLogRetentionReady,
  })
}

/** Refetch AI usage charts and breakdowns for a project. */
export function refetchProjectAIUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      query.queryKey[0] === 'usage-events' &&
      query.queryKey[1] === 'ai',
  })
}

/** Refetch compute usage charts (executions, GB-hours) for a project. */
export function refetchProjectComputeUsageQueries(
  queryClient: QueryClient,
  projectId: string,
) {
  const computeScopes = new Set([
    'executions',
    'function-executions',
    'site-executions',
    'gb-hours',
    'function-gb-hours',
    'site-gb-hours',
    'video-gb-hours',
    'sandbox-gb-hours',
  ])

  return queryClient.refetchQueries({
    predicate: (query) =>
      Array.isArray(query.queryKey) &&
      query.queryKey.includes('project') &&
      query.queryKey.includes(projectId) &&
      ((query.queryKey[0] === 'usage-events' &&
        typeof query.queryKey[1] === 'string' &&
        computeScopes.has(query.queryKey[1])) ||
        (query.queryKey[0] === 'usage-breakdown' &&
          query.queryKey[1] === 'compute-resources')),
  })
}

export type { ComputeBreakdownResourceMap } from '@/lib/usage/resolve-compute-breakdown-resources'

export type { StorageBreakdownResourceMap } from '@/lib/usage/resolve-storage-breakdown-resources'

export type { DatabaseBreakdownResourceMap } from '@/lib/usage/resolve-database-breakdown-resources'

export type { UsageChartInterval } from '@/lib/usage/chart-interval'
export { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
