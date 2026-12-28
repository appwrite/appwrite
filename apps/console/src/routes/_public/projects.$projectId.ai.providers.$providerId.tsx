import { createFileRoute, Outlet, redirect } from '@tanstack/react-router'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import {
  aiDataPolicyQueryOptions,
  aiProviderQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/providers/$providerId',
)({
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId, providerId } = params
    const { queryClient } = context
    if (!projectId || !providerId) return
    // A member without this tab's read scope opens the first tab they can.
    const redirectTo = await getAITabRedirect(
      queryClient,
      projectId,
      'providers',
    )
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }
    // Resolves the project region before project-scoped calls. The API refuses
    // providers on a plan without AI: the page shows the upgrade curtain.
    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) {
      return { provider: null }
    }
    // The page renders its own not-found and error states.
    const [provider] = await Promise.all([
      queryClient
        .ensureQueryData(aiProviderQueryOptions(projectId, providerId))
        .catch(() => null),
      queryClient
        .ensureQueryData(aiDataPolicyQueryOptions(projectId))
        .catch(() => null),
    ])
    return { provider }
  },
  head: ({ loaderData }) => ({
    meta: [
      {
        title: pageTitle(loaderData?.provider?.name ?? 'Provider', 'AI'),
      },
    ],
  }),
  component: ProviderLayout,
})

function ProviderLayout() {
  return <Outlet />
}
