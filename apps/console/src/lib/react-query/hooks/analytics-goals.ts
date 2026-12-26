/** Analytics goals and conversions. */

import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import {
  AnalyticsGoalType,
  ID,
  Query,
  type AnalyticsDimension,
  type Models,
} from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  analyticsFilterQueries,
  analyticsFiltersKey,
  isAnalyticsFilterShapeSupported,
  type AnalyticsFilter,
} from '@/lib/analytics/analytics-filters'
import {
  analyticsRangeKey,
  withReadTimeout,
  type AnalyticsRange,
} from './analytics'
import { DEFAULT_STALE_TIME, isClientQueryEnabled } from './constants'

/** The API's per-request page cap; a property holds at most 1,000 goals. */
const GOALS_PAGE_SIZE = 100

const NO_FILTERS: readonly AnalyticsFilter[] = []

export async function fetchAnalyticsGoals(
  projectId: string,
  propertyId: string,
) {
  const goals: Models.AnalyticsGoal[] = []
  for (;;) {
    const response = await withReadTimeout(
      'goals',
      sdk.forProject(projectId).analytics.listGoals({
        propertyId,
        queries: [
          Query.orderAsc('name'),
          Query.limit(GOALS_PAGE_SIZE),
          Query.offset(goals.length),
        ],
      }),
    )
    goals.push(...response.goals)
    if (
      response.goals.length < GOALS_PAGE_SIZE ||
      goals.length >= response.total
    ) {
      return goals
    }
  }
}

export function analyticsGoalsQueryOptions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['analytics', 'goals', projectId, propertyId],
    queryFn: () => fetchAnalyticsGoals(projectId!, propertyId!),
    enabled: !!projectId && !!propertyId && isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
  })
}

export function useAnalyticsGoals(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const { data, isLoading, error } = useQuery(
    analyticsGoalsQueryOptions(projectId, propertyId),
  )
  return { goals: data ?? [], isLoading, error }
}

/**
 * Metrics read with conversion params. `dimension: 'goal'` returns one row per
 * goal; `goalId` adds the conversion columns to any other shape.
 */
export async function fetchAnalyticsConversions(
  projectId: string,
  propertyId: string,
  range: AnalyticsRange,
  params: {
    goalId?: string
    dimension?: AnalyticsDimension
    limit?: number
    propKey?: string
  },
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
) {
  const response = await withReadTimeout(
    'conversions',
    sdk.forProject(projectId).analytics.listMetrics({
      propertyId,
      queries: analyticsFilterQueries(filters),
      startAt: range.startAt,
      endAt: range.endAt,
      goalId: params.goalId,
      dimensions: params.dimension ? [params.dimension] : undefined,
      limit: params.limit,
      propKey: params.propKey,
    }),
  )
  return response.metrics ?? []
}

export function useAnalyticsConversions(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
  range: AnalyticsRange,
  params: {
    goalId?: string
    dimension?: AnalyticsDimension
    limit?: number
    propKey?: string
  },
  filters: readonly AnalyticsFilter[] = NO_FILTERS,
  enabled = true,
) {
  const supported = isAnalyticsFilterShapeSupported(
    filters,
    params.dimension
      ? {
          kind: 'breakdown',
          dimension: params.dimension,
        }
      : { kind: 'flat' },
  )
  const { data, isLoading, error } = useQuery({
    queryKey: [
      'analytics',
      'conversions',
      projectId,
      propertyId,
      analyticsRangeKey(range),
      params.goalId ?? null,
      params.dimension ?? null,
      params.limit ?? null,
      params.propKey ?? null,
      ...analyticsFiltersKey(filters),
    ],
    queryFn: () =>
      fetchAnalyticsConversions(
        projectId!,
        propertyId!,
        range,
        params,
        filters,
      ),
    enabled:
      enabled &&
      supported &&
      !!projectId &&
      !!propertyId &&
      isClientQueryEnabled,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
  })
  return { metrics: data ?? [], isLoading, error, unsupported: !supported }
}

export type SaveAnalyticsGoalInput = {
  /** Omit to create a goal. */
  goalId?: string
  name: string
  type: AnalyticsGoalType
  eventName: string
  pagePath: string
  queries: string[]
}

export function useSaveAnalyticsGoal(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (input: SaveAnalyticsGoalInput) => {
      if (!projectId || !propertyId) throw new Error('Property is required')
      const isEvent = input.type === AnalyticsGoalType.Event
      const body = {
        propertyId,
        name: input.name.trim(),
        type: input.type,
        eventName: isEvent ? input.eventName.trim() : '',
        pagePath: isEvent ? '' : input.pagePath.trim(),
        queries: input.queries,
      }
      const { analytics } = sdk.forProject(projectId)
      return input.goalId
        ? await analytics.updateGoal({ ...body, goalId: input.goalId })
        : await analytics.createGoal({ ...body, goalId: ID.unique() })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['analytics', 'goals', projectId, propertyId],
      })
      await queryClient.invalidateQueries({
        queryKey: ['analytics', 'conversions', projectId, propertyId],
      })
    },
  })
}

export function useDeleteAnalyticsGoal(
  projectId: string | null | undefined,
  propertyId: string | null | undefined,
) {
  const queryClient = useQueryClient()

  return useMutation({
    mutationFn: async (goalId: string) => {
      if (!projectId || !propertyId) throw new Error('Property is required')
      await sdk.forProject(projectId).analytics.deleteGoal({
        propertyId,
        goalId,
      })
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: ['analytics', 'goals', projectId, propertyId],
      })
      await queryClient.invalidateQueries({
        queryKey: ['analytics', 'conversions', projectId, propertyId],
      })
    },
  })
}
