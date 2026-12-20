import { createFileRoute, redirect } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/projects/$projectId/ai/guardrails/View'
import { loadProjectSupportsAI } from '@/components/pages/projects/$projectId/shared/AIPlanGate'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import {
  aiGuardrailsQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import { pageTitle } from '@/lib/utils/page-title'

const searchSchema = z.object({
  /** Opens the drawer of this guardrail. */
  guardrailId: z.string().optional().catch(undefined),
})

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/guardrails',
)({
  head: () => ({ meta: [{ title: pageTitle('Guardrails', 'AI') }] }),
  validateSearch: searchSchema,
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context
    // A member without this tab's read scope opens the first tab they can.
    const redirectTo = await getAITabRedirect(
      queryClient,
      projectId,
      'guardrails',
    )
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }

    // Resolves the project region before project-scoped calls.
    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    if (!(await loadProjectSupportsAI(queryClient, projectId))) return

    // The page renders its own error state with a retry.
    await queryClient
      .ensureQueryData(aiGuardrailsQueryOptions(projectId))
      .catch(() => null)
  },
  component: GuardrailsPage,
})

function GuardrailsPage() {
  const { projectId } = Route.useParams()
  return <View key={`ai-guardrails-${projectId}`} />
}
