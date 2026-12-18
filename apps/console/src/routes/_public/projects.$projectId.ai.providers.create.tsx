import { createFileRoute, redirect } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'
import { getAITabRedirect } from '@/lib/console-rbac-loader'
import { pageTitle } from '@/lib/utils/page-title'

const CreateProviderWizardView = lazy(() =>
  import(
    '@/components/pages/projects/$projectId/ai/providers/create/CreateProviderWizardView'
  ).then((m) => ({ default: m.CreateProviderWizardView })),
)

function CreateProviderWizardPage() {
  return (
    <Suspense fallback={null}>
      <CreateProviderWizardView />
    </Suspense>
  )
}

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
  // Disable lazy split for this route to match other create wizards.
  codeSplitGroupings: [],
  component: CreateProviderWizardPage,
})
