import { createFileRoute, redirect } from '@tanstack/react-router'
import type { CreateProviderWizardView } from '@/components/pages/projects/$projectId/ai/providers/create/CreateProviderWizardView'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import { pageTitle } from '@/lib/utils/page-title'

// The wizard is a page, so it stays out of the route tree every page boots
// from. The loader waits for it instead, and the route renders it directly.
let LoadedWizard: typeof CreateProviderWizardView | undefined

export const Route = createFileRoute(
  '/_public/projects/$projectId/ai/providers/create',
)({
  head: () => ({
    meta: [{ title: pageTitle('Add provider', 'AI') }],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const [redirectTo, wizard] = await Promise.all([
      // A member without the providers read scope opens the first tab they can.
      getAITabRedirect(context.queryClient, projectId, 'providers'),
      import('@/components/pages/projects/$projectId/ai/providers/create/CreateProviderWizardView'),
    ])
    LoadedWizard = wizard.CreateProviderWizardView
    if (redirectTo) {
      throw redirect({ to: redirectTo, params: { projectId }, replace: true })
    }
  },
  // The wizard loads with the route, so the providers page stays on screen
  // until it can show. A lazy view left the page blank for a moment, and
  // the project banner went away before the wizard covered it.
  codeSplitGroupings: [],
  component: () => (LoadedWizard ? <LoadedWizard /> : null),
})
