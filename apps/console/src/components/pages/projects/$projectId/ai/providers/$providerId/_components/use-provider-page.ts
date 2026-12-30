import { useParams } from '@tanstack/react-router'
import { DEFAULT_AI_DATA_POLICY } from '@/lib/ai/providers'
import { useAIDataPolicy, useAIProvider } from '@/lib/react-query/hooks'
import { useProjectSupportsAI } from '../../../../shared/AIPlanGate'
import { useAIAccess } from '../../../_components/use-ai-access'

/**
 * What both tabs of a provider's page read: the provider, the project's AI
 * data policy, the plan and what the member may do. Nothing is asked for on a
 * plan without AI, where the API refuses it.
 */
export function useProviderPage() {
  const params = useParams({ strict: false })
  const projectId = params.projectId as string
  const providerId = params.providerId as string

  const {
    supportsAI,
    isLoading: planLoading,
    organizationId,
  } = useProjectSupportsAI(projectId)
  const access = useAIAccess(projectId)

  const aiProjectId = supportsAI ? projectId : null
  const providerQuery = useAIProvider(aiProjectId, providerId)
  const policyQuery = useAIDataPolicy(aiProjectId)

  return {
    projectId,
    providerId,
    provider: providerQuery.data,
    providerError: providerQuery.error,
    isProviderLoading: providerQuery.isLoading,
    isProviderFetching: providerQuery.isFetching,
    refetchProvider: providerQuery.refetch,
    /** A project that set no policy allows every model. */
    policy: policyQuery.data ?? DEFAULT_AI_DATA_POLICY,
    /** Until the policy is read, nothing can be said to be blocked or not. */
    isPolicyLoading: policyQuery.isLoading,
    supportsAI,
    planLoading,
    organizationId,
    ...access,
  }
}
