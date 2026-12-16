/**
 * React Query hooks for AI
 *
 * Handles the project's AI generations and its AI data policy.
 */

import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import { Query } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import type {
  AIDataPolicy,
  AIGeneration,
  AIGenerationList,
  AIRegion,
} from '@/lib/appwrite/ai'
import {
  AI_GENERATIONS_DEFAULT_PAGE_SIZE,
  DEFAULT_STALE_TIME,
} from './constants'

/** An `async` generation finishes in the background, so poll while one is processing. */
const GENERATION_POLL_INTERVAL = 3 * 1000

export const AI_GENERATIONS_DEFAULT_SORT_BY = '$createdAt'
export const AI_GENERATIONS_DEFAULT_SORT_ORDER: 'asc' | 'desc' = 'desc'

/** Query key prefixes, for refetching after a generation is created or deleted. */
export const aiKeys = {
  generations: (projectId: string | null | undefined) =>
    ['ai-generations', 'project', projectId] as const,
  generation: (
    projectId: string | null | undefined,
    generationId: string | null | undefined,
  ) => ['ai-generation', 'project', projectId, generationId] as const,
  dataPolicy: (projectId: string | null | undefined) =>
    ['ai-data-policy', 'project', projectId] as const,
}

export function isGenerationProcessing(
  generation: Pick<AIGeneration, 'status'>,
): boolean {
  return generation.status === 'processing'
}

// ============================================================================
// QUERY FUNCTIONS
// ============================================================================

/** Query function to fetch a page of generations, newest first unless sorted. */
export async function fetchAIGenerations(
  projectId: string,
  page: number,
  limit: number,
  filterQueries?: string[],
  sortBy: string = AI_GENERATIONS_DEFAULT_SORT_BY,
  sortOrder: 'asc' | 'desc' = AI_GENERATIONS_DEFAULT_SORT_ORDER,
): Promise<AIGenerationList> {
  if (!projectId) return { generations: [], total: 0 }
  const response = await sdk.forProject(projectId).ai.listGenerations({
    queries: [
      ...(filterQueries ?? []),
      sortOrder === 'asc' ? Query.orderAsc(sortBy) : Query.orderDesc(sortBy),
      Query.limit(limit),
      Query.offset(page * limit),
    ],
  })
  return {
    generations: response.generations ?? [],
    total: response.total ?? 0,
  }
}

export async function fetchAIGeneration(
  projectId: string,
  generationId: string,
): Promise<AIGeneration> {
  if (!projectId || !generationId) {
    throw new Error('Project ID and Generation ID are required')
  }
  return await sdk.forProject(projectId).ai.getGeneration({ generationId })
}

export async function fetchAIDataPolicy(
  projectId: string,
): Promise<AIDataPolicy> {
  return await sdk.forProject(projectId).ai.getDataPolicy()
}

// ============================================================================
// QUERY OPTIONS
// ============================================================================

export function aiGenerationsQueryOptions(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = AI_GENERATIONS_DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
  sortBy: string = AI_GENERATIONS_DEFAULT_SORT_BY,
  sortOrder: 'asc' | 'desc' = AI_GENERATIONS_DEFAULT_SORT_ORDER,
) {
  return queryOptions({
    queryKey: [
      ...aiKeys.generations(projectId),
      page,
      limit,
      filterQueries,
      sortBy,
      sortOrder,
    ],
    queryFn: () =>
      fetchAIGenerations(
        projectId!,
        page,
        limit,
        filterQueries,
        sortBy,
        sortOrder,
      ),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    refetchInterval: (query) =>
      query.state.data?.generations.some(isGenerationProcessing)
        ? GENERATION_POLL_INTERVAL
        : false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function aiGenerationQueryOptions(
  projectId: string | null | undefined,
  generationId: string | null | undefined,
) {
  return queryOptions({
    queryKey: aiKeys.generation(projectId, generationId),
    queryFn: () => fetchAIGeneration(projectId!, generationId!),
    enabled: !!projectId && !!generationId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchInterval: (query) =>
      query.state.data && isGenerationProcessing(query.state.data)
        ? GENERATION_POLL_INTERVAL
        : false,
    gcTime: projectId && generationId ? 5 * 60 * 1000 : 0,
  })
}

export function aiDataPolicyQueryOptions(projectId: string | null | undefined) {
  return queryOptions({
    queryKey: aiKeys.dataPolicy(projectId),
    queryFn: () => fetchAIDataPolicy(projectId!),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

// ============================================================================
// HOOKS
// ============================================================================

export function useAIGenerations(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = AI_GENERATIONS_DEFAULT_PAGE_SIZE,
  filterQueries?: string[],
  sortBy: string = AI_GENERATIONS_DEFAULT_SORT_BY,
  sortOrder: 'asc' | 'desc' = AI_GENERATIONS_DEFAULT_SORT_ORDER,
) {
  const query = useQuery(
    aiGenerationsQueryOptions(
      projectId,
      page,
      limit,
      filterQueries,
      sortBy,
      sortOrder,
    ),
  )
  return {
    generations: query.data?.generations ?? [],
    total: query.data?.total ?? 0,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    isFetched: query.isFetched,
    error: query.error,
    refetch: query.refetch,
  }
}

export function useAIGeneration(
  projectId: string | null | undefined,
  generationId: string | null | undefined,
) {
  return useQuery(aiGenerationQueryOptions(projectId, generationId))
}

export function useAIDataPolicy(projectId: string | null | undefined) {
  return useQuery(aiDataPolicyQueryOptions(projectId))
}

// ============================================================================
// MUTATIONS
// ============================================================================

/** Deletes one or more generations, then refetches the list. Their files stay in Storage. */
export function useDeleteAIGenerations(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async (generationIds: string[]) => {
      const ai = sdk.forProject(projectId).ai
      await Promise.all(
        generationIds.map((generationId) =>
          ai.deleteGeneration({ generationId }),
        ),
      )
    },
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: aiKeys.generations(projectId),
      })
    },
  })
}

/** Only the params sent change. */
export function useUpdateAIDataPolicy(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (params: {
      retention?: boolean
      regions?: AIRegion[]
      training?: boolean
    }) => sdk.forProject(projectId).ai.updateDataPolicy(params),
    onSuccess: (policy) => {
      queryClient.setQueryData(aiKeys.dataPolicy(projectId), policy)
    },
  })
}
