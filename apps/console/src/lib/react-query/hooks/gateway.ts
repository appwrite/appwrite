/**
 * React Query hooks for Gateway
 *
 * Handles the project's model providers and the models each one offers.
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
  GatewayModel,
  GatewayModelList,
  GatewayProvider,
  GatewayProviderCreateParams,
  GatewayProviderCreateType,
  GatewayProviderList,
  GatewayProviderUpdateParams,
} from '@/lib/appwrite/gateway'
import { DEFAULT_PAGE_SIZE, DEFAULT_STALE_TIME } from './constants'

/** A project has few providers: one page holds them all. */
const PROVIDERS_LIMIT = 100

/** Query key prefixes, for refetching after a provider changes. */
export const gatewayKeys = {
  providers: (projectId: string | null | undefined) =>
    ['gateway-providers', 'project', projectId] as const,
  provider: (
    projectId: string | null | undefined,
    providerId: string | null | undefined,
  ) => ['gateway-provider', 'project', projectId, providerId] as const,
  /** Every model query of the project, or of one provider. */
  models: (projectId: string | null | undefined, providerId?: string | null) =>
    providerId === undefined
      ? (['gateway-models', 'project', projectId] as const)
      : (['gateway-models', 'project', projectId, providerId] as const),
}

// ============================================================================
// QUERY FUNCTIONS
// ============================================================================

/** Query function to fetch the project's providers, `appwrite` first. */
export async function fetchGatewayProviders(
  projectId: string,
): Promise<GatewayProviderList> {
  if (!projectId) return { providers: [], total: 0 }
  const response = await sdk.forProject(projectId).gateway.listProviders({
    queries: [Query.limit(PROVIDERS_LIMIT)],
  })
  return { providers: response.providers ?? [], total: response.total ?? 0 }
}

export async function fetchGatewayProvider(
  projectId: string,
  providerId: string,
): Promise<GatewayProvider> {
  if (!projectId || !providerId) {
    throw new Error('Project ID and Provider ID are required')
  }
  return await sdk.forProject(projectId).gateway.getProvider({ providerId })
}

/**
 * Query function to fetch a page of a provider's models, in the provider's
 * order. `search` matches any part of a model's ID. A project's own provider
 * is asked for its models on every call.
 */
export async function fetchGatewayModels(
  projectId: string,
  providerId: string,
  page: number,
  limit: number,
  search?: string,
): Promise<GatewayModelList> {
  const term = search?.trim()
  const response = await sdk.forProject(projectId).gateway.listModels({
    providerId,
    queries: [
      ...(term ? [Query.contains('$id', [term])] : []),
      Query.limit(limit),
      Query.offset(page * limit),
    ],
  })
  return { models: response.models ?? [], total: response.total ?? 0 }
}

export async function fetchGatewayModel(
  projectId: string,
  providerId: string,
  modelId: string,
): Promise<GatewayModel> {
  return await sdk
    .forProject(projectId)
    .gateway.getModel({ providerId, modelId })
}

// ============================================================================
// QUERY OPTIONS
// ============================================================================

export function gatewayProvidersQueryOptions(
  projectId: string | null | undefined,
) {
  return queryOptions({
    queryKey: gatewayKeys.providers(projectId),
    queryFn: () => fetchGatewayProviders(projectId!),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}

export function gatewayProviderQueryOptions(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
) {
  return queryOptions({
    queryKey: gatewayKeys.provider(projectId, providerId),
    queryFn: () => fetchGatewayProvider(projectId!, providerId!),
    enabled: !!projectId && !!providerId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    gcTime: projectId && providerId ? 5 * 60 * 1000 : 0,
  })
}

export function gatewayModelsQueryOptions(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
) {
  const term = search?.trim() || undefined
  return queryOptions({
    queryKey: [...gatewayKeys.models(projectId, providerId), page, limit, term],
    queryFn: () =>
      fetchGatewayModels(projectId!, providerId!, page, limit, term),
    enabled: !!projectId && !!providerId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    placeholderData: keepPreviousData,
    gcTime: projectId && providerId ? 5 * 60 * 1000 : 0,
  })
}

export function gatewayModelQueryOptions(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  modelId: string | null | undefined,
) {
  return queryOptions({
    queryKey: [...gatewayKeys.models(projectId, providerId), 'model', modelId],
    queryFn: () => fetchGatewayModel(projectId!, providerId!, modelId!),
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

export function useGatewayProviders(projectId: string | null | undefined) {
  const query = useQuery(gatewayProvidersQueryOptions(projectId))
  return {
    providers: query.data?.providers ?? [],
    total: query.data?.total ?? 0,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    error: query.error,
    refetch: query.refetch,
  }
}

export function useGatewayProvider(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
) {
  return useQuery(gatewayProviderQueryOptions(projectId, providerId))
}

/** `enabled: false` skips the request, e.g. while a provider is disabled. */
export function useGatewayModels(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
  enabled: boolean = true,
) {
  const options = gatewayModelsQueryOptions(
    projectId,
    providerId,
    page,
    limit,
    search,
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

export function useGatewayModel(
  projectId: string | null | undefined,
  providerId: string | null | undefined,
  modelId: string | null | undefined,
) {
  return useQuery(gatewayModelQueryOptions(projectId, providerId, modelId))
}

// ============================================================================
// MUTATIONS
// ============================================================================

export type CreateGatewayProviderData = GatewayProviderCreateParams & {
  type: GatewayProviderCreateType
  /** Custom providers only. */
  endpoint?: string
}

export type UpdateGatewayProviderData = GatewayProviderUpdateParams & {
  type: GatewayProviderCreateType
  /** Custom providers only. */
  endpoint?: string
}

/** Each provider type has its own create method, like Messaging providers. */
export async function createGatewayProvider(
  projectId: string,
  { type, endpoint, ...params }: CreateGatewayProviderData,
): Promise<GatewayProvider> {
  const gateway = sdk.forProject(projectId).gateway
  switch (type) {
    case 'openai':
      return await gateway.createOpenAIProvider(params)
    case 'anthropic':
      return await gateway.createAnthropicProvider(params)
    case 'gemini':
      return await gateway.createGeminiProvider(params)
    case 'openrouter':
      return await gateway.createOpenRouterProvider(params)
    case 'custom':
      return await gateway.createCustomProvider({
        ...params,
        endpoint: endpoint ?? '',
      })
  }
}

/** A provider is updated through the method of its own type. */
export async function updateGatewayProvider(
  projectId: string,
  { type, endpoint, ...params }: UpdateGatewayProviderData,
): Promise<GatewayProvider> {
  const gateway = sdk.forProject(projectId).gateway
  switch (type) {
    case 'openai':
      return await gateway.updateOpenAIProvider(params)
    case 'anthropic':
      return await gateway.updateAnthropicProvider(params)
    case 'gemini':
      return await gateway.updateGeminiProvider(params)
    case 'openrouter':
      return await gateway.updateOpenRouterProvider(params)
    case 'custom':
      return await gateway.updateCustomProvider({ ...params, endpoint })
  }
}

export function useCreateGatewayProvider(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (data: CreateGatewayProviderData) =>
      createGatewayProvider(projectId, data),
    onSuccess: async (provider) => {
      queryClient.setQueryData(
        gatewayKeys.provider(projectId, provider.$id),
        provider,
      )
      await queryClient.refetchQueries({
        queryKey: gatewayKeys.providers(projectId),
      })
    },
  })
}

/** A new key, allowlist or status changes what the provider lists, so its models are read again. */
export function useUpdateGatewayProvider(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (data: UpdateGatewayProviderData) =>
      updateGatewayProvider(projectId, data),
    onSuccess: async (provider) => {
      queryClient.setQueryData(
        gatewayKeys.provider(projectId, provider.$id),
        provider,
      )
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: gatewayKeys.providers(projectId),
        }),
        queryClient.invalidateQueries({
          queryKey: gatewayKeys.models(projectId, provider.$id),
        }),
      ])
    },
  })
}

export function useDeleteGatewayProvider(projectId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (providerId: string) =>
      sdk.forProject(projectId).gateway.deleteProvider({ providerId }),
    // The provider's own queries are left alone: its page is still mounted
    // until it navigates away, and removing them would ask for it once more.
    onSuccess: async () => {
      await queryClient.refetchQueries({
        queryKey: gatewayKeys.providers(projectId),
      })
    },
  })
}
