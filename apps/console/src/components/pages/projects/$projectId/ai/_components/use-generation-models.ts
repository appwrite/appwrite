/**
 * What the create generation drawer knows about models before a request is
 * sent: the text models to suggest, the one to start with, and the reason a
 * typed model is likely to be refused. All of it is advice. The API takes any
 * `<providerId>/<model>` and decides for itself.
 */

import { useMemo } from 'react'
import { useQueries, type UseQueryResult } from '@tanstack/react-query'
import type { AIDataPolicy, AIGenerationType } from '@/lib/appwrite/ai'
import type {
  GatewayModel,
  GatewayModelList,
  GatewayProvider,
} from '@/lib/appwrite/gateway'
import type { AIParamError } from '@/lib/ai/param-validation'
import {
  APPWRITE_PROVIDER_ID,
  GENERATION_PROVIDER_TYPES,
  getAIDataPolicyViolation,
  getGatewayProviderTypeInfo,
  isModelAllowed,
  joinModel,
  splitModel,
  type AIDataPolicyViolation,
  type AIDataTerms,
} from '@/lib/gateway/providers'
import {
  gatewayModelsQueryOptions,
  useAIDataPolicy,
  useGatewayProviders,
} from '@/lib/react-query/hooks'

/** How many models of each provider are suggested. The field takes any other. */
const SUGGESTIONS_PER_PROVIDER = 100

type ProviderModels = { models: GatewayModel[]; isPending: boolean }

const NO_PROVIDERS: GatewayProvider[] = []

// A stable function, so the combined result changes only when a list does.
function combineProviderModels(
  results: UseQueryResult<GatewayModelList>[],
): ProviderModels[] {
  return results.map((result) => ({
    // A provider whose list fails contributes nothing.
    models: result.data?.models ?? [],
    isPending: result.isPending,
  }))
}

export type GenerationModels = {
  providers: GatewayProvider[]
  /** Whether the providers are listed, so a missing one is known to be missing. */
  providersReady: boolean
  /** Unknown while it loads, and when it can't be read. */
  policy: AIDataPolicy | undefined
  /** `<providerId>/<model>` of the text models of every enabled provider. */
  textSuggestions: string[]
  /**
   * The text model to start with: the first one of the preferred provider,
   * or else the first one the data policy allows. Undefined while the lists
   * load, null when there is none to suggest.
   */
  defaultTextModel: string | null | undefined
}

/** Pass `null` as the project to ask for nothing. */
export function useGenerationModels(
  projectId: string | null,
  preferredProviderId?: string,
): GenerationModels {
  const {
    providers: listedProviders,
    isLoading: providersLoading,
    error: providersError,
  } = useGatewayProviders(projectId)
  // One empty list for as long as there are none, so nothing below recomputes.
  const providers = listedProviders.length > 0 ? listedProviders : NO_PROVIDERS
  const policyQuery = useAIDataPolicy(projectId)
  const policy = policyQuery.data
  const policyPending = !!projectId && policyQuery.isPending

  const enabledProviders = useMemo(
    () => providers.filter((provider) => provider.enabled),
    [providers],
  )
  const lists = useQueries({
    queries: enabledProviders.map((provider) =>
      gatewayModelsQueryOptions(
        projectId,
        provider.$id,
        0,
        SUGGESTIONS_PER_PROVIDER,
      ),
    ),
    combine: combineProviderModels,
  })

  const textSuggestions = useMemo(
    () =>
      enabledProviders.flatMap((provider, index) =>
        (lists[index]?.models ?? []).map((model) =>
          joinModel(provider.$id, model.$id),
        ),
      ),
    [enabledProviders, lists],
  )

  const defaultTextModel = useMemo(() => {
    if (!projectId) return null
    if (providersLoading || policyPending) return undefined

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
    preferredProviderId,
    enabledProviders,
    lists,
    policy,
  ])

  return {
    providers,
    providersReady: !!projectId && !providersLoading && !providersError,
    policy,
    textSuggestions,
    defaultTextModel,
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

const UNSUPPORTED_TYPE_WARNINGS: Record<
  Exclude<AIGenerationType, 'text'>,
  string
> = {
  image: '{provider} providers cannot generate images.',
  speech: '{provider} providers cannot generate speech.',
  video: '{provider} providers cannot generate videos.',
}

/**
 * The first reason the API is likely to refuse the model, or null when none
 * is known. English source copy with placeholders: see `formatParamError`.
 * `gatewayModel` is the typed text model, once the API has returned it.
 */
export function getModelWarning({
  type,
  model,
  models,
  gatewayModel,
}: {
  type: AIGenerationType
  model: string
  models: GenerationModels
  gatewayModel?: GatewayModel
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
  if (
    type !== 'text' &&
    !GENERATION_PROVIDER_TYPES[type].includes(provider.provider)
  ) {
    return {
      message: UNSUPPORTED_TYPE_WARNINGS[type],
      replacements: {
        provider: getGatewayProviderTypeInfo(provider.provider).name,
      },
    }
  }
  if (modelId && !isModelAllowed(provider.models, modelId)) {
    return {
      message: 'This model is not in the allowed models of the provider.',
    }
  }

  // The models of `appwrite` declare their own terms: without the model, they
  // are not known. A project's own provider declares them for all its models.
  const terms: AIDataTerms | undefined =
    gatewayModel ?? (providerId === APPWRITE_PROVIDER_ID ? undefined : provider)
  if (models.policy && terms) {
    const violation = getAIDataPolicyViolation(models.policy, terms)
    if (violation) return { message: POLICY_WARNINGS[violation] }
  }
  return null
}
