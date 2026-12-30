import { createFileRoute, redirect } from '@tanstack/react-router'
import { CreateProviderWizardView } from '@/components/pages/projects/$projectId/ai/providers/create/CreateProviderWizardView'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/providers/create',
)({
  head: () => ({
    meta: [{ title: pageTitle('Add provider', 'AI') }],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    // A member without the providers read scope opens the first tab they can.
    const redirectTo = await getAITabRedirect(
      context.queryClient,
      projectId,
      'providers',
    )
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }
  },
  // The wizard loads with the route, so the providers page stays on screen
  // until it can show. A lazy view left the page blank for a moment, and
  // the project banner went away before the wizard covered it.
  codeSplitGroupings: [],
  component: CreateProviderWizardView,
})
