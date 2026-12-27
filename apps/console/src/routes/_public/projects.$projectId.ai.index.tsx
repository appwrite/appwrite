import { createFileRoute, redirect } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/overview/View'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { getOpenAITabs } from '@/lib/console-rbac-loader'
import {
  aiDataPolicyQueryOptions,
  aiGenerationsQueryOptions,
  aiGuardrailsQueryOptions,
  aiProvidersQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

/**
 * Search params of the generations list, which opened on this URL before the
 * overview did. A link with any of them still opens what it meant.
 */
const OVERVIEW_GENERATIONS_LIMIT = 5
const GENERATIONS_SEARCH_KEYS = [
  'generationId',
  'create',
  'model',
  'provider',
  'search',
  'query',
  'page',
  'limit',
  'sort',
]

export const Route = createFileRoute('/_public/projects/$projectId/ai/')({
  head: () => ({ meta: [{ title: pageTitle('Overview', 'AI') }] }),
  beforeLoad: ({ params, location }) => {
    const search = location.search as Record<string, unknown>
    if (GENERATIONS_SEARCH_KEYS.some((key) => search[key] !== undefined)) {
      throw redirect({
        to: '/projects/$projectId/ai/generations',
        params: { projectId: params.projectId },
        search,
        replace: true,
      })
    }
  },
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context

    // Resolves the project region before project-scoped calls. The API refuses
    // AI on a plan without it: the page shows the upgrade curtain instead.
    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) return

    // Only what the member can read. Providers, guardrails and the policy are
    // the tabs' own requests, so those tabs open at once from here. The cards
    // show their own errors.
    const tabs = await getOpenAITabs(queryClient, projectId)
    await Promise.all([
      tabs.includes('generations')
        ? queryClient.prefetchQuery(
            aiGenerationsQueryOptions(projectId, 0, OVERVIEW_GENERATIONS_LIMIT),
          )
        : null,
      tabs.includes('providers')
        ? queryClient.prefetchQuery(aiProvidersQueryOptions(projectId))
        : null,
      tabs.includes('guardrails')
        ? queryClient.prefetchQuery(aiGuardrailsQueryOptions(projectId))
        : null,
      tabs.includes('data-policy')
        ? queryClient.prefetchQuery(aiDataPolicyQueryOptions(projectId))
        : null,
    ])
  },
  component: AIOverviewPage,
})

function AIOverviewPage() {
  const { projectId } = Route.useParams()
  return <View key={`ai-${projectId}-overview`} />
}
