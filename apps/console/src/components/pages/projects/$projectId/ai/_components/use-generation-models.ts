/**
 * What the create generation drawer knows about models before a request is
 * sent: the models of the picked type to suggest, the one to start with, and
 * the reason a typed model is likely to be refused. All of it is advice. The
 * API takes any `<providerId>/<model>` and decides for itself.
 */

import { useCallback, useMemo } from 'react'
import { useQueries, type UseQueryResult } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import {
  getModelTypes,
  modelTypeQuery,
  type AIGenerationType,
} from '@/lib/ai/generations'
import type { AIParamError } from '@/lib/ai/param-validation'
import {
  APPWRITE_PROVIDER_ID,
  getAIDataPolicyViolation,
  isModelAllowed,
  joinModel,
  splitModel,
  type AIDataPolicyViolation,
  type AIDataTerms,
} from '@/lib/ai/providers'
import {
  aiModelsQueryOptions,
  useAIDataPolicy,
  useAIProviders,
} from '@/lib/react-query/hooks'

/** How many models of each provider are suggested. The field takes any other. */
const SUGGESTIONS_PER_PROVIDER = 100

type ProviderModels = {
  models: Models.AiModel[]
  isPending: boolean
  isError: boolean
}

const NO_PROVIDERS: Models.AiProvider[] = []

// Stable for a type, so the combined result changes only when a list does.
function combineProviderModels(
  results: UseQueryResult<Models.AiModelList>[],
): ProviderModels[] {
  return results.map((result) => ({
    // A provider whose list fails contributes nothing.
    models: result.data?.models ?? [],
    isPending: result.isPending,
    isError: result.isError,
  }))
}

export type GenerationModels = {
  providers: Models.AiProvider[]
  /** Whether the providers are listed, so a missing one is known to be missing. */
  providersReady: boolean
  /** Unknown while it loads, and when it can't be read. */
  policy: Models.PolicyAiData | undefined
  /** `<providerId>/<model>` of the models of the type, from every enabled provider. */
  suggestions: string[]
  /**
   * The model of the type to start with: the first one of the preferred
   * provider, or else the first one the data policy allows. Undefined while
   * the lists load, null when there is none to suggest.
   */
  defaultModel: string | null | undefined
  /** A provider's models of the type could not be listed. */
  modelsFailed: boolean
}

/**
 * The models of one type, as the providers list them. Pass `null` as the
 * project to ask for nothing.
 */
export function useGenerationModels(
  projectId: string | null,
  type: AIGenerationType,
  preferredProviderId?: string,
): GenerationModels {
  const {
    providers: listedProviders,
    isLoading: providersLoading,
    error: providersError,
  } = useAIProviders(projectId)
  // One empty list for as long as there are none, so nothing below recomputes.
  const providers = listedProviders.length > 0 ? listedProviders : NO_PROVIDERS
  const policyQuery = useAIDataPolicy(projectId)
  const policy = policyQuery.data
  const policyPending = !!projectId && policyQuery.isPending

  const enabledProviders = useMemo(
    () => providers.filter((provider) => provider.enabled),
    [providers],
  )
  // A new function for each type: TanStack Query reuses a combined result
  // until its function changes, so a stable one would hand the lists of the
  // type picked before to the first render of the next.
  const combine = useCallback(
    (results: UseQueryResult<Models.AiModelList>[]) => ({
      type,
      lists: combineProviderModels(results),
    }),
    [type],
  )
  const combined = useQueries({
    queries: enabledProviders.map((provider) => ({
      ...aiModelsQueryOptions(
        projectId,
        provider.$id,
        0,
        SUGGESTIONS_PER_PROVIDER,
        undefined,
        { filterQueries: [modelTypeQuery(type)] },
      ),
      // The models of the type picked before are not the ones of this type.
      placeholderData: undefined,
    })),
    combine,
  })
  const lists = combined.lists

  const suggestions = useMemo(
    () =>
      enabledProviders.flatMap((provider, index) =>
        (lists[index]?.models ?? []).map((model) =>
          joinModel(provider.$id, model.$id),
        ),
      ),
    [enabledProviders, lists],
  )

  const defaultModel = useMemo(() => {
    if (!projectId) return null
    if (providersLoading || policyPending || combined.type !== type) {
      return undefined
    }

    const preferredIndex = preferredProviderId
      ? enabledProviders.findIndex(
          (provider) => provider.$id === preferredProviderId,
        )
      : -1
    if (preferredIndex !== -1) {
      const preferred = lists[preferredIndex]
      if (!preferred || preferred.isPending) return undefined
      const first = preferred.models[0]
      if (first) return joinModel(preferredProviderId!, first.$id)
    }

    let fallback: string | null = null
    for (const [index, provider] of enabledProviders.entries()) {
      const list = lists[index]
      if (!list || list.isPending) return undefined
      const allowed = list.models.find(
        (model) => !policy || !getAIDataPolicyViolation(policy, model),
      )
      if (allowed) return joinModel(provider.$id, allowed.$id)
      const first = list.models[0]
      if (fallback === null && first) {
        fallback = joinModel(provider.$id, first.$id)
      }
    }
    return fallback
  }, [
    projectId,
    providersLoading,
    policyPending,
    combined.type,
    type,
    preferredProviderId,
    enabledProviders,
    lists,
    policy,
  ])

  return {
    providers,
    providersReady: !!projectId && !providersLoading && !providersError,
    policy,
    suggestions,
    defaultModel,
    modelsFailed: combined.type === type && lists.some((list) => list.isError),
  }
}

const POLICY_WARNINGS: Record<AIDataPolicyViolation, string> = {
  retention:
    'The AI data policy of this project blocks this model: it may keep the data it is sent.',
  region:
    'The AI data policy of this project blocks this model: it does not run in an allowed region.',
  training:
    'The AI data policy of this project blocks this model: it may train on the data it is sent.',
}

const WRONG_TYPE_WARNINGS: Record<AIGenerationType, string> = {
  text: 'This model does not generate text.',
  image: 'This model does not generate images.',
  speech: 'This model does not generate speech.',
  video: 'This model does not generate videos.',
}

/**
 * The first reason the API is likely to refuse the model, or null when none
 * is known. English source copy with placeholders: see `formatParamError`.
 * `listedModel` is the typed model, once the API has returned it.
 */
export function getModelWarning({
  type,
  model,
  models,
  listedModel,
}: {
  type: AIGenerationType
  model: string
  models: GenerationModels
  listedModel?: Models.AiModel
}): AIParamError | null {
  const { providerId, modelId } = splitModel(model.trim())
  if (!providerId || !models.providersReady) return null

  const provider = models.providers.find((item) => item.$id === providerId)
  if (!provider) {
    return {
      message: 'The provider "{providerId}" was not found in this project.',
      replacements: { providerId },
    }
  }
  if (!provider.enabled) {
    return { message: 'This provider is disabled.' }
  }
  if (modelId && !isModelAllowed(provider.models, modelId)) {
    return {
      message: 'This model is not in the allowed models of the provider.',
    }
  }
  if (listedModel && !getModelTypes(listedModel).includes(type)) {
    return { message: WRONG_TYPE_WARNINGS[type] }
  }

  // The models of `appwrite` declare their own terms: without the model, they
  // are not known. A project's own provider declares them for all its models.
  const terms: AIDataTerms | undefined =
    listedModel ?? (providerId === APPWRITE_PROVIDER_ID ? undefined : provider)
  if (models.policy && terms) {
    const violation = getAIDataPolicyViolation(models.policy, terms)
    if (violation) return { message: POLICY_WARNINGS[violation] }
  }
  return null
}
