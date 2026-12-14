import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/overview/Overview'
import {
  apiKeysQueryOptions,
  platformsQueryOptions,
  bandwidthOverviewQueryOptions,
  requestsOverviewQueryOptions,
  executionsOverviewQueryOptions,
  gbHoursOverviewQueryOptions,
  overviewStorageOverviewQueryOptions,
  projectQueryOptions,
  organizationPlanQueryOptions,
  overviewDatabasesQueryOptions,
  overviewSitesQueryOptions,
  overviewFunctionsQueryOptions,
  overviewBucketsQueryOptions,
  overviewUsersQueryOptions,
  overviewTopicsQueryOptions,
} from '@/lib/react-query/hooks'
import { DEFAULT_STALE_TIME } from '@/lib/react-query/hooks/constants'
import { consoleAccountQueryOptions } from '@/lib/react-query/hooks/auth'
import { ensureProjectRegion } from '@/lib/project-region'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import {
  OVERVIEW_CHART_TAB_ORDER,
  type OverviewChartTabId,
} from '@/lib/overview-chart-tabs'
import { pageTitle } from '@/lib/utils/page-title'
import { resolveUsageChartFiltersFromPrefs } from '@/lib/usage/usage-chart-filters'
import { getUsageLogRetentionHoursFromPlan } from '@/lib/usage/usage-log-retention'
import { canShowBandwidthUsageBreakdown } from '@/lib/usage/aggregate-only-metrics'
import type { UserPrefs } from '@/lib/user-prefs-keys'

export const Route = createFileRoute('/_public/projects/$projectId/overview')({
  head: () => ({ meta: [{ title: pageTitle('Dashboard') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return undefined
    const { projectId } = params
    const { queryClient } = context
    if (!projectId) return undefined

    // Budget/plan-locked orgs block billable project APIs; skip prefetch so the curtain can render.
    if (context.budgetLimitReached || context.planUsageLimitReached) {
      return undefined
    }

    try {
      // Parent layout loader may still be resolving region; register before project-scoped prefetch.
      await ensureProjectRegion(queryClient, projectId)

      // Share the in-flight key request with its card and reuse it on short return visits.
      void queryClient.prefetchQuery({
        ...apiKeysQueryOptions(projectId),
        gcTime: DEFAULT_STALE_TIME,
      })

      // Non-critical data: prefetch in the background so the page can render immediately.
      void queryClient
        .prefetchQuery(platformsQueryOptions(projectId))
        .catch(() => undefined)
      void queryClient
        .prefetchQuery(overviewDatabasesQueryOptions(projectId))
        .catch(() => undefined)
      void queryClient
        .prefetchQuery(overviewSitesQueryOptions(projectId))
        .catch(() => undefined)
      void queryClient
        .prefetchQuery(overviewFunctionsQueryOptions(projectId))
        .catch(() => undefined)
      void queryClient
        .prefetchQuery(overviewBucketsQueryOptions(projectId))
        .catch(() => undefined)
      void queryClient
        .prefetchQuery(overviewUsersQueryOptions(projectId))
        .catch(() => undefined)
      void queryClient
        .prefetchQuery(overviewTopicsQueryOptions(projectId))
        .catch(() => undefined)

      if (getActiveProfileFeatures().usageStats) {
        const [project, account] = await Promise.all([
          queryClient
            .ensureQueryData(projectQueryOptions(projectId))
            .catch(() => null),
          queryClient
            .ensureQueryData(consoleAccountQueryOptions())
            .catch(() => null),
        ])
        const organizationPlan = project?.teamId
          ? await queryClient
              .ensureQueryData(organizationPlanQueryOptions(project.teamId))
              .catch(() => null)
          : null
        const logRetentionHours =
          getUsageLogRetentionHoursFromPlan(organizationPlan)
        const usageChartFilters = resolveUsageChartFiltersFromPrefs(
          account?.prefs as UserPrefs | undefined,
          organizationPlan,
        )
        const parsedRange = {
          from: usageChartFilters.dateRange.from!,
          to: usageChartFilters.dateRange.to!,
        }
        const chartInterval = usageChartFilters.chartInterval

        // Usage is non-critical: prefetch in background; page renders with chart skeletons.
        const chartArgs = [
          projectId,
          parsedRange,
          chartInterval,
          false,
          undefined,
          logRetentionHours,
        ] as const
        const prefetch: Record<OverviewChartTabId, () => Promise<void>> = {
          bandwidth: () =>
            queryClient.prefetchQuery(
              bandwidthOverviewQueryOptions(...chartArgs),
            ),
          requests: () =>
            queryClient.prefetchQuery(
              requestsOverviewQueryOptions(...chartArgs),
            ),
          storage: () =>
            queryClient.prefetchQuery(
              overviewStorageOverviewQueryOptions(...chartArgs),
            ),
          executions: () =>
            queryClient.prefetchQuery(
              executionsOverviewQueryOptions(...chartArgs),
            ),
          gbhours: () =>
            queryClient.prefetchQuery(
              gbHoursOverviewQueryOptions(...chartArgs),
            ),
        }
        const usagePrefetchTasks = OVERVIEW_CHART_TAB_ORDER.map((tabId) =>
          prefetch[tabId](),
        )
        // The default tab's top consumers are their own query: grouping by
        // path is far slower than the chart and must not hold it.
        if (canShowBandwidthUsageBreakdown(organizationPlan)) {
          usagePrefetchTasks.push(
            queryClient.prefetchQuery(
              bandwidthOverviewQueryOptions(
                projectId,
                parsedRange,
                chartInterval,
                true,
                undefined,
                logRetentionHours,
                undefined,
                false,
              ),
            ),
          )
        }

        void Promise.all(usagePrefetchTasks).catch(() => undefined)
      }
    } catch (error) {
      console.warn('Failed to fetch overview data in loader:', error)
      return undefined
    }
  },
  component: ProjectOverviewPage,
})

function ProjectOverviewPage() {
  const { projectId } = Route.useParams()
  return <View projectId={projectId} />
}
