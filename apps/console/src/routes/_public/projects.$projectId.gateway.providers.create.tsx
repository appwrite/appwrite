import { createFileRoute } from '@tanstack/react-router'
import { lazy, Suspense } from 'react'
import { pageTitle } from '@/lib/utils/page-title'

const CreateProviderWizardView = lazy(() =>
  import(
    '@/components/pages/projects/$projectId/gateway/providers/create/CreateProviderWizardView'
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
  '/_public/projects/$projectId/gateway/providers/create',
)({
  head: () => ({
    meta: [{ title: pageTitle('Add provider', 'Gateway') }],
  }),
  // Disable lazy split for this route to match other create wizards.
  codeSplitGroupings: [],
  component: CreateProviderWizardPage,
})
