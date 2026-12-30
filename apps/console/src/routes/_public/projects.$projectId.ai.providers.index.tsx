import { createFileRoute, redirect } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/providers/View'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import {
  aiDataPolicyQueryOptions,
  aiProvidersQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/providers/',
)({
  head: () => ({ meta: [{ title: pageTitle('Providers', 'AI') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context
    // A member without this tab's read scope opens the first tab they can.
    const redirectTo = await getAITabRedirect(
      queryClient,
      projectId,
      'providers',
    )
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }

    // Resolves the project region before project-scoped calls.
    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) return

    // The page renders its own error state with a retry.
    await Promise.all([
      queryClient
        .ensureQueryData(aiProvidersQueryOptions(projectId))
        .catch(() => null),
      queryClient
        .ensureQueryData(aiDataPolicyQueryOptions(projectId))
        .catch(() => null),
    ])
  },
  component: ProvidersPage,
})

function ProvidersPage() {
  const { projectId } = Route.useParams()
  return <View key={`ai-providers-${projectId}`} />
}
