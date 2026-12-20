import { createFileRoute, redirect } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/ai/data-policy/View'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import {
  aiDataPolicyQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/data-policy',
)({
  head: () => ({ meta: [{ title: pageTitle('Data policy', 'AI') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context
    // A member without this tab's read scope opens the first tab they can.
    const redirectTo = await getAITabRedirect(
      queryClient,
      projectId,
      'data-policy',
    )
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) return

    // The page renders its own error state with a retry.
    await queryClient
      .ensureQueryData(aiDataPolicyQueryOptions(projectId))
      .catch(() => null)
  },
  component: View,
})
