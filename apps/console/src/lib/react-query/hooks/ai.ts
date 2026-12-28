/**
 * React Query hooks for AI
 *
 * Handles the project's AI generations, its model providers with the models
 * each one offers, its guardrails, and its AI data policy.
 */

import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQueries,
  useQuery,
  useQueryClient,
  type QueryClient,
} from '@tanstack/react-query'
import {
  AIGuardrailType,
  AIProviderType,
  ProjectPolicyId,
  Query,
  type AIRegion,
  type Models,
} from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import type { AIGeneration, AIMethodParams } from '@/lib/ai/generations'
import {
  GUARDRAIL_USER_KINDS,
  type GuardrailUsage,
  type GuardrailUserKind,
  type GuardrailUsers,
} from '@/lib/ai/guardrail-usage'
import { AI_MAX_GUARDRAILS } from '@/lib/ai/guardrails'
import type { AIProviderCreateType } from '@/lib/ai/providers'
import { toAIModelId } from '@/lib/table-filters/filter-configs/ai-models'
import {
  AI_GENERATIONS_DEFAULT_PAGE_SIZE,
  DEFAULT_PAGE_SIZE,
  DEFAULT_STALE_TIME,
} from './constants'

/** An `async` generation finishes in the background, so poll while one is processing. */
const GENERATION_POLL_INTERVAL = 3 * 1000

/** A project has few providers: one page holds them all. */
const PROVIDERS_LIMIT = 100

/** How many API keys, functions or sites are named where a guardrail is used. */
const GUARDRAIL_USERS_LIMIT = 5

export const AI_GENERATIONS_DEFAULT_SORT_BY = '$createdAt'
export const AI_GENERATIONS_DEFAULT_SORT_ORDER: 'asc' | 'desc' = 'desc'

/** Query key prefixes, for refetching after a generation or a provider changes. */
export const aiKeys = {
  generations: (projectId: string | null | undefined) =>
    ['ai-generations', 'project', projectId] as const,
  generation: (
    projectId: string | null | undefined,
    generationId: string | null | undefined,
  ) => ['ai-generation', 'project', projectId, generationId] as const,
  dataPolicy: (projectId: string | null | undefined) =>
    ['ai-data-policy', 'project', projectId] as const,
  providers: (projectId: string | null | undefined) =>
    ['ai-providers', 'project', projectId] as const,
  provider: (
    projectId: string | null | undefined,
    providerId: string | null | undefined,
  ) => ['ai-provider', 'project', projectId, providerId] as const,
  guardrails: (projectId: string | null | undefined) =>
    ['ai-guardrails', 'project', projectId] as const,
  /** Every model query of the project, or of one provider. */
  models: (projectId: string | null | undefined, providerId?: string | null) =>
    providerId === undefined
      ? (['ai-models', 'project', projectId] as const)
      : (['ai-models', 'project', projectId, providerId] as const),
}

export function isGenerationProcessing(
  generation: Pick<AIGeneration, 'status'>,
): boolean {
  return generation.status === 'processing'
}

/** What a cached page of generations holds. */
type AIGenerationsPage = { total: number; generations: AIGeneration[] }

/**
 * Puts a generation the Console was given, by the request that created it or
 * by a realtime event, into the caches: its details, and every cached page
 * that lists it. A new one goes on top of the first page of the newest-first
 * list with no filters, the page a generation just created belongs to.
 *
 * The API logs a generation a moment after it answers (an `async` one at
 * once), so reading the list or the generation right away can miss it: the
 * caches take what was returned instead of asking again.
 */
export function mergeAIGenerationIntoCache(
  queryClient: QueryClient,
  projectId: string,
  generation: AIGeneration,
): void {
  // Events can arrive out of order: a finished generation stays finished.
  const keep = (cached: AIGeneration | undefined) =>
    cached &&
    !isGenerationProcessing(cached) &&
    isGenerationProcessing(generation)

  const cached = queryClient.getQueryData<AIGeneration>(
    aiKeys.generation(projectId, generation.$id),
  )
  if (!keep(cached)) {
    queryClient.setQueryData(
      aiKeys.generation(projectId, generation.$id),
      generation,
    )
  }

  for (const [queryKey, page] of queryClient.getQueriesData<AIGenerationsPage>({
    queryKey: aiKeys.generations(projectId),
  })) {
    if (!page) continue
    const index = page.generations.findIndex(
      (item) => item.$id === generation.$id,
    )
    if (index >= 0) {
      if (keep(page.generations[index])) continue
      const generations = [...page.generations]
      generations[index] = generation
      queryClient.setQueryData(queryKey, { ...page, generations })
      continue
    }
    // [...prefix, page, limit, filterQueries, sortBy, sortOrder]
    const [, , , pageIndex, limit, filterQueries, sortBy, sortOrder] =
      queryKey as [
        unknown,
        unknown,
        unknown,
        number,
        number,
        string[] | undefined,
        string,
        string,
      ]
    const isNewestFirstPage =
      pageIndex === 0 &&
      !filterQueries?.length &&
      sortBy === AI_GENERATIONS_DEFAULT_SORT_BY &&
      sortOrder === 'desc'
    if (!isNewestFirstPage) continue
    queryClient.setQueryData(queryKey, {
      total: page.total + 1,
      generations: [generation, ...page.generations].slice(0, limit),
    })
  }
}

/** Takes a deleted generation out of its details and the cached pages. */
export function removeAIGenerationFromCache(
  queryClient: QueryClient,
  projectId: string,
  generationId: string,
): void {
  queryClient.removeQueries({
    queryKey: aiKeys.generation(projectId, generationId),
  })
  for (const [queryKey, page] of queryClient.getQueriesData<AIGenerationsPage>({
    queryKey: aiKeys.generations(projectId),
  })) {
    if (!page?.generations.some((item) => item.$id === generationId)) continue
    queryClient.setQueryData(queryKey, {
      total: Math.max(0, page.total - 1),
      generations: page.generations.filter((item) => item.$id !== generationId),
    })
  }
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
): Promise<{ total: number; generations: AIGeneration[] }> {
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
    generations: (response.generations ?? []) as AIGeneration[],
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
  return (await sdk
    .forProject(projectId)
    .ai.getGeneration({ generationId })) as AIGeneration
}

export async function fetchAIDataPolicy(
  projectId: string,
): Promise<Models.PolicyAiData> {
  return (await sdk.forProject(projectId).project.getPolicy({
    policyId: ProjectPolicyId.Aidata,
  })) as Models.PolicyAiData
}

/** Query function to fetch the project's providers, `appwrite` first. */
export async function fetchAIProviders(
  projectId: string,
): Promise<Models.AiProviderList> {
  if (!projectId) return { providers: [], total: 0 }
  const response = await sdk.forProject(projectId).ai.listProviders({
    queries: [Query.limit(PROVIDERS_LIMIT)],
  })
  return { providers: response.providers ?? [], total: response.total ?? 0 }
}

export async function fetchAIProvider(
  projectId: string,
  providerId: string,
): Promise<Models.AiProvider> {
  if (!projectId || !providerId) {
    throw new Error('Project ID and Provider ID are required')
  }
  return await sdk.forProject(projectId).ai.getProvider({ providerId })
}

/**
 * Query function to fetch the project's guardrails, oldest first. One page
 * holds as many as a project can have.
 */
export async function fetchAIGuardrails(
  projectId: string,
): Promise<Models.AiGuardrailList> {
  return await sdk.forProject(projectId).ai.listGuardrails({
    queries: [Query.limit(AI_MAX_GUARDRAILS)],
  })
}

export async function fetchAIGuardrail(
  projectId: string,
  guardrailId: string,
): Promise<Models.AiGuardrail> {
  return await sdk.forProject(projectId).ai.getGuardrail({ guardrailId })
}

/** Query function to fetch the first API keys, functions or sites that have the guardrail. */
export async function fetchAIGuardrailUsers(
  projectId: string,
  guardrailId: string,
  kind: GuardrailUserKind,
): Promise<GuardrailUsers> {
  const { project, functions, sites } = sdk.forProject(projectId)
  const params = {
    queries: [
      Query.contains('guardrailIds', [guardrailId]),
      Query.limit(GUARDRAIL_USERS_LIMIT),
    ],
    total: true,
  }
  const users = (
    total: number,
    rows: GuardrailUsers['items'],
  ): GuardrailUsers => ({
    total,
    items: rows.map(({ $id, name }) => ({ $id, name })),
  })
  switch (kind) {
    case 'apiKeys': {
      const { total, keys } = await project.listKeys(params)
      return users(total, keys)
    }
    case 'functions': {
      const response = await functions.list(params)
      return users(response.total, response.functions)
    }
    case 'sites': {
      const response = await sites.list(params)
      return users(response.total, response.sites)
    }
  }
}

/** Filters and order of a models list, as the models table sets them. */
export type AIModelsListOptions = {
  /** Query strings from the filters. */
  filterQueries?: string[]
  /** Without it, the models come in the provider's order. */
  sortBy?: string
  sortOrder?: 'asc' | 'desc'
}

/**
 * Query function to fetch a page of a provider's models, in the provider's
 * order unless `sortBy` is set. `search` matches any part of a model's ID. A
 * project's own provider is asked for its models on every call.
 */
export async function fetchAIModels(
  projectId: string,
  providerId: string,
  page: number,
  limit: number,
  search?: string,
  { filterQueries, sortBy, sortOrder = 'asc' }: AIModelsListOptions = {},
): Promise<Models.AiModelList> {
  // A search for `<provider>/<model>`, as the list shows it, finds the model.
  const term = search?.trim() && toAIModelId(search.trim(), providerId)
  const response = await sdk.forProject(projectId).ai.listModels({
    providerId,
    queries: [
      ...(term ? [Query.contains('$id', [term])] : []),
      ...(filterQueries ?? []),
      ...(sortBy
        ? [
            sortOrder === 'desc'
              ? Query.orderDesc(sortBy)
              : Query.orderAsc(sortBy),
          ]
        : []),
      Query.limit(limit),
      Query.offset(page * limit),
    ],
  })
  return { models: response.models ?? [], total: response.total ?? 0 }
}

export async function fetchAIModel(
  projectId: string,
  providerId: string,
  modelId: string,
): Promise<Models.AiModel> {
  return await sdk.forProject(projectId).ai.getModel({ providerId, modelId })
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

export function aiProvidersQueryOptions(projectId: string | null | undefined) {
  return queryOptions({
    queryKey: aiKeys.providers(projectId),
    queryFn: () => fetchAIProviders(projectId!),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function aiProviderQueryOptions(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
) {
  return queryOptions({
    queryKey: aiKeys.provider(projectId, providerId),
    queryFn: () => fetchAIProvider(projectId!, providerId!),
    enabled: !!projectId && !!providerId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    gcTime: projectId && providerId ? 5 * 60 * 1000 : 0,
  })
}

export function aiGuardrailsQueryOptions(projectId: string | null | undefined) {
  return queryOptions({
    queryKey: aiKeys.guardrails(projectId),
    queryFn: () => fetchAIGuardrails(projectId!),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

/**
 * Under the key of the kind's own lists, so what refreshes those, such as
 * saving a function, refreshes this too.
 */
export function aiGuardrailUsersQueryOptions(
  projectId: string,
  guardrailId: string,
  kind: GuardrailUserKind,
) {
  const listKey =
    kind === 'apiKeys' ? ['apiKeys', projectId] : [kind, 'project', projectId]
  return queryOptions({
    queryKey: [...listKey, 'guardrail', guardrailId],
    queryFn: () => fetchAIGuardrailUsers(projectId, guardrailId, kind),
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: true,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: 5 * 60 * 1000,
  })
}

export function aiModelsQueryOptions(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  list: AIModelsListOptions = {},
) {
  const term = search?.trim() || undefined
  const filterQueries = list.filterQueries?.length
    ? list.filterQueries
    : undefined
  const sortBy = list.sortBy || undefined
  const sortOrder = sortBy ? (list.sortOrder ?? 'asc') : undefined
  return queryOptions({
    queryKey: [
      ...aiKeys.models(projectId, providerId),
      page,
      limit,
      term,
      ...(filterQueries || sortBy
        ? [{ filterQueries, sortBy, sortOrder }]
        : []),
    ],
    queryFn: () =>
      fetchAIModels(projectId!, providerId!, page, limit, term, {
        filterQueries,
        sortBy,
        sortOrder,
      }),
    enabled: !!projectId && !!providerId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    gcTime: projectId && providerId ? 5 * 60 * 1000 : 0,
  })
}

export function aiModelQueryOptions(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  modelId: string | null | undefined,
) {
  return queryOptions({
    queryKey: [...aiKeys.models(projectId, providerId), 'model', modelId],
    queryFn: () => fetchAIModel(projectId!, providerId!, modelId!),
    enabled: !!projectId && !!providerId && !!modelId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    gcTime: projectId && providerId && modelId ? 5 * 60 * 1000 : 0,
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

export function useAIProviders(projectId: string | null | undefined) {
  const query = useQuery(aiProvidersQueryOptions(projectId))
  return {
    providers: query.data?.providers ?? [],
    total: query.data?.total ?? 0,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    error: query.error,
    refetch: query.refetch,
  }
}

export function useAIProvider(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
) {
  return useQuery(aiProviderQueryOptions(projectId, providerId))
}

export function useAIGuardrails(projectId: string | null | undefined) {
  const query = useQuery(aiGuardrailsQueryOptions(projectId))
  return {
    guardrails: query.data?.guardrails ?? [],
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    error: query.error,
    refetch: query.refetch,
  }
}

/**
 * What has the guardrail, of the kinds the member can read. Undefined until
 * every request has ended; a kind whose request failed is left out.
 */
export function useAIGuardrailUsage(
  projectId: string,
  guardrailId: string,
  kinds: GuardrailUserKind[],
): GuardrailUsage | undefined {
  return useQueries({
    queries: kinds.map((kind) =>
      aiGuardrailUsersQueryOptions(projectId, guardrailId, kind),
    ),
    combine: (results) =>
      results.some((result) => result.isPending)
        ? undefined
        : Object.fromEntries(
            results.flatMap((result, index) =>
              result.isSuccess ? [[kinds[index], result.data]] : [],
            ),
          ),
  })
}

/** What has the guardrail, as far as it was loaded before and hasn't changed since. */
export function getLoadedAIGuardrailUsage(
  queryClient: QueryClient,
  projectId: string,
  guardrailId: string,
): GuardrailUsage {
  return Object.fromEntries(
    GUARDRAIL_USER_KINDS.flatMap((kind) => {
      const state = queryClient.getQueryState(
        aiGuardrailUsersQueryOptions(projectId, guardrailId, kind).queryKey,
      )
      return state?.status === 'success' && !state.isInvalidated
        ? [[kind, state.data]]
        : []
    }),
  )
}

/** `enabled: false` skips the request, e.g. while a provider is disabled. */
export function useAIModels(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  enabled: boolean = true,
  list?: AIModelsListOptions,
) {
  const options = aiModelsQueryOptions(
    projectId,
    providerId,
    page,
    limit,
    search,
    list,
  )
  const query = useQuery({ ...options, enabled: options.enabled && enabled })
  return {
    models: query.data?.models ?? [],
    total: query.data?.total ?? 0,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    isFetched: query.isFetched,
    error: query.error,
    refetch: query.refetch,
  }
}

export function useAIModel(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  modelId: string | null | undefined,
) {
  return useQuery(aiModelQueryOptions(projectId, providerId, modelId))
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
    }) => sdk.forProject(projectId).project.updateAIDataPolicy(params),
    onSuccess: (policy) => {
      queryClient.setQueryData(aiKeys.dataPolicy(projectId), policy)
    },
  })
}

export type CreateAIProviderData = AIMethodParams<'createOpenAIProvider'> & {
  type: AIProviderCreateType
  /** Custom providers only. */
  endpoint?: string
}

export type UpdateAIProviderData = AIMethodParams<'updateOpenAIProvider'> & {
  type: AIProviderCreateType
  /** Custom providers only. */
  endpoint?: string
}

/** Each provider type has its own create method, like Messaging providers. */
export async function createAIProvider(
  projectId: string,
  { type, endpoint, ...params }: CreateAIProviderData,
): Promise<Models.AiProvider> {
  const ai = sdk.forProject(projectId).ai
  switch (type) {
    case AIProviderType.Openai:
      return await ai.createOpenAIProvider(params)
    case AIProviderType.Anthropic:
      return await ai.createAnthropicProvider(params)
    case AIProviderType.Gemini:
      return await ai.createGeminiProvider(params)
    case AIProviderType.Openrouter:
      return await ai.createOpenRouterProvider(params)
    case AIProviderType.Custom:
      return await ai.createCustomProvider({
        ...params,
        endpoint: endpoint ?? '',
      })
  }
}

/** A provider is updated through the method of its own type. */
export async function updateAIProvider(
  projectId: string,
  { type, endpoint, ...params }: UpdateAIProviderData,
): Promise<Models.AiProvider> {
  const ai = sdk.forProject(projectId).ai
  switch (type) {
    case AIProviderType.Openai:
      return await ai.updateOpenAIProvider(params)
    case AIProviderType.Anthropic:
      return await ai.updateAnthropicProvider(params)
    case AIProviderType.Gemini:
      return await ai.updateGeminiProvider(params)
    case AIProviderType.Openrouter:
      return await ai.updateOpenRouterProvider(params)
    case AIProviderType.Custom:
      return await ai.updateCustomProvider({ ...params, endpoint })
  }
}

export function useCreateAIProvider(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (data: CreateAIProviderData) =>
      createAIProvider(projectId, data),
    onSuccess: async (provider) => {
      queryClient.setQueryData(
        aiKeys.provider(projectId, provider.$id),
        provider,
      )
      await queryClient.refetchQueries({
        queryKey: aiKeys.providers(projectId),
      })
    },
  })
}

/** A new key, allowlist or status changes what the provider lists, so its models are read again. */
export function useUpdateAIProvider(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (data: UpdateAIProviderData) =>
      updateAIProvider(projectId, data),
    onSuccess: async (provider) => {
      queryClient.setQueryData(
        aiKeys.provider(projectId, provider.$id),
        provider,
      )
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: aiKeys.providers(projectId),
        }),
        queryClient.invalidateQueries({
          queryKey: aiKeys.models(projectId, provider.$id),
        }),
      ])
    },
  })
}

export function useDeleteAIProvider(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (providerId: string) =>
      sdk.forProject(projectId).ai.deleteProvider({ providerId }),
    // The provider's own queries are left alone: its page is still mounted
    // until it navigates away, and removing them would ask for it once more.
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: aiKeys.providers(projectId),
      })
    },
  })
}

type AIGuardrailLists = {
  /** Personal data guardrails only. */
  personalDataTypes?: AIMethodParams<'createPersonalDataGuardrail'>['personalDataTypes']
  /** Regex guardrails only. */
  regexPatterns?: string[]
  /** Words guardrails only. */
  wordsList?: string[]
}

export type CreateAIGuardrailData = AIMethodParams<'createSecretsGuardrail'> &
  AIGuardrailLists & { type: AIGuardrailType }

export type UpdateAIGuardrailData = AIMethodParams<'updateSecretsGuardrail'> &
  AIGuardrailLists & { type: AIGuardrailType }

/** Each guardrail type has its own create method, like the providers. */
export async function createAIGuardrail(
  projectId: string,
  {
    type,
    personalDataTypes = [],
    regexPatterns = [],
    wordsList = [],
    ...params
  }: CreateAIGuardrailData,
): Promise<Models.AiGuardrail> {
  const ai = sdk.forProject(projectId).ai
  switch (type) {
    case AIGuardrailType.Secrets:
      return await ai.createSecretsGuardrail(params)
    case AIGuardrailType.PersonalData:
      return await ai.createPersonalDataGuardrail({
        ...params,
        personalDataTypes,
      })
    case AIGuardrailType.Regex:
      return await ai.createRegexGuardrail({ ...params, regexPatterns })
    case AIGuardrailType.Words:
      return await ai.createWordsGuardrail({ ...params, wordsList })
  }
}

/** A guardrail is updated through the method of its own type. Only the params sent change. */
export async function updateAIGuardrail(
  projectId: string,
  {
    type,
    personalDataTypes,
    regexPatterns,
    wordsList,
    ...params
  }: UpdateAIGuardrailData,
): Promise<Models.AiGuardrail> {
  const ai = sdk.forProject(projectId).ai
  switch (type) {
    case AIGuardrailType.Secrets:
      return await ai.updateSecretsGuardrail(params)
    case AIGuardrailType.PersonalData:
      return await ai.updatePersonalDataGuardrail({
        ...params,
        personalDataTypes,
      })
    case AIGuardrailType.Regex:
      return await ai.updateRegexGuardrail({ ...params, regexPatterns })
    case AIGuardrailType.Words:
      return await ai.updateWordsGuardrail({ ...params, wordsList })
  }
}

export function useCreateAIGuardrail(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (data: CreateAIGuardrailData) =>
      createAIGuardrail(projectId, data),
    onSuccess: () =>
      queryClient.refetchQueries({ queryKey: aiKeys.guardrails(projectId) }),
  })
}

export function useUpdateAIGuardrail(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (data: UpdateAIGuardrailData) =>
      updateAIGuardrail(projectId, data),
    onSuccess: () =>
      queryClient.refetchQueries({ queryKey: aiKeys.guardrails(projectId) }),
  })
}

export function useDeleteAIGuardrail(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (guardrailId: string) =>
      sdk.forProject(projectId).ai.deleteGuardrail({ guardrailId }),
    onSuccess: async () => {
      // The API took it off every API key, function and site that listed it,
      // and their queries are not read again when their page opens.
      for (const queryKey of [
        ['apiKeys', projectId],
        ['function', 'project', projectId],
        ['functions', 'project', projectId],
        ['site', 'project', projectId],
        ['sites', 'project', projectId],
      ]) {
        queryClient.removeQueries({ queryKey, type: 'inactive' })
      }
      await queryClient.refetchQueries({
        queryKey: aiKeys.guardrails(projectId),
      })
    },
  })
}
