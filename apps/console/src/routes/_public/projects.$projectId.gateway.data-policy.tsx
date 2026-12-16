import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/gateway/data-policy/View'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import {
  aiDataPolicyQueryOptions,
  gatewayProvidersQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/gateway/data-policy',
)({
  head: () => ({ meta: [{ title: pageTitle('Data policy', 'Gateway') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) return

    // The page renders its own error state with a retry.
    await Promise.all([
      queryClient
        .ensureQueryData(aiDataPolicyQueryOptions(projectId))
        .catch(() => null),
      queryClient
        .ensureQueryData(gatewayProvidersQueryOptions(projectId))
        .catch(() => null),
    ])
  },
  component: View,
})
