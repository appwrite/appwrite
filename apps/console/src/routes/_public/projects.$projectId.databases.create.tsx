import { createFileRoute, useNavigate, useParams } from '@tanstack/react-router'
import { lazy, Suspense, useEffect } from 'react'
import { isCloudDedicatedDatabasesEnabled } from '@/lib/database-routes'
import {
  createDatabaseWizardSearchSchema,
  parseCreateDatabaseWizardInitialDbType,
} from '@/lib/databases/create-database-wizard-search'
import { projectSupportsDedicatedDatabaseCompute } from '@/lib/databases/dedicated-database-regions'
import { pageTitle } from '@/lib/utils/page-title'

const CreateDatabaseWizardView = lazy(() =>
  import(
    '@/components/pages/projects/$projectId/databases/create/CreateDatabaseWizardView'
  ).then((m) => ({ default: m.CreateDatabaseWizardView })),
)

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/create',
)({
  head: () => ({
    meta: [{ title: pageTitle('Create database', 'Databases') }],
  }),
  validateSearch: createDatabaseWizardSearchSchema,
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId } = params
    const { queryClient } = context
    if (!projectId) return

    const [
      { projectQueryOptions },
      { organizationPlanQueryOptions },
      {
        databaseSpecificationsQueryOptions,
        enabledDatabaseSpecificationsSources,
      },
    ] = await Promise.all([
      import('@/lib/react-query/hooks/projects'),
      import('@/lib/react-query/hooks/organizations'),
      import('@/lib/react-query/hooks/databases'),
    ])

    const projectData = await queryClient.ensureQueryData(
      projectQueryOptions(projectId),
    )
    if (projectData?.teamId) {
      await queryClient
        .ensureQueryData(organizationPlanQueryOptions(projectData.teamId))
        .catch(() => null)
    }
    const shouldPrefetchSpecs = projectSupportsDedicatedDatabaseCompute(
      projectData?.region,
    )
    if (shouldPrefetchSpecs) {
      await Promise.all(
        enabledDatabaseSpecificationsSources().map((source) =>
          queryClient.ensureQueryData(
            databaseSpecificationsQueryOptions(projectId, source),
          ),
        ),
      )
    }
  },
  // Disable lazy split for this route: avoids dev failures loading
  // `*.tsx?tsr-split=component` (e.g. rolldown/vite transform or HMR edge cases).
  codeSplitGroupings: [],
  component: CreateDatabaseWizardPage,
})

function CreateDatabaseWizardPage() {
  const { projectId } = useParams({ strict: false })
  const { type } = Route.useSearch({ strict: false })
  const navigate = useNavigate()
  const showWizard = isCloudDedicatedDatabasesEnabled()
  const initialDbType = parseCreateDatabaseWizardInitialDbType(type)

  useEffect(() => {
    if (!showWizard && projectId) {
      navigate({
        to: '/projects/$projectId/databases',
        params: { projectId },
        search: { create: 'database' },
        replace: true,
      })
    }
  }, [showWizard, projectId, navigate])

  if (!showWizard) {
    return null
  }

  return (
    <Suspense fallback={null}>
      <CreateDatabaseWizardView initialDbType={initialDbType} />
    </Suspense>
  )
}
