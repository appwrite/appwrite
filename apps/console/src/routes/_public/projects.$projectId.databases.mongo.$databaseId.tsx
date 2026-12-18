import { createFileRoute, Outlet, redirect } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import {
  getActiveProfileFeatures,
  isCloudProfile,
} from '@/lib/console-profiles'
import { throwRedirectIfDedicatedDatabaseProvisioning } from '@/lib/databases/dedicated-database-provisioning-access'
import { mongoNav } from '@/lib/mongo-database-routes'
import { DatabaseTypeUnavailable } from '@/components/pages/projects/$projectId/databases/_components/DatabaseTypeUnavailable'
import { MongoShell } from '@/components/pages/projects/$projectId/databases/mongo/MongoShell'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId',
)({
  head: () => ({ meta: [{ title: pageTitle('MongoDB', 'Databases') }] }),
  beforeLoad: async ({ params, context, location }) => {
    if (typeof window === 'undefined') return

    const { projectId, databaseId } = params
    const { queryClient } = context

    if (!isCloudProfile()) {
      return
    }

    // MongoDB stays behind its flag, like the database list and the create
    // wizard. Feature overrides live in localStorage, so only the client can
    // resolve them.
    if (!getActiveProfileFeatures().nativeDbsMongo) {
      throw redirect({
        to: '/projects/$projectId/databases',
        params: { projectId },
        replace: true,
      })
    }

    const [
      { projectQueryOptions },
      { mongoDatabaseQueryOptions, isMongoEngine },
    ] = await Promise.all([
      import('@/lib/react-query/hooks/projects'),
      import('@/lib/react-query/hooks/mongo-databases'),
    ])

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    const database = await queryClient.ensureQueryData(
      mongoDatabaseQueryOptions(projectId, databaseId),
    )

    if (!database || !isMongoEngine(database.engine)) {
      throw redirect({
        to: '/projects/$projectId/databases',
        params: { projectId },
        replace: true,
      })
    }

    throwRedirectIfDedicatedDatabaseProvisioning(
      database.status,
      location.pathname,
      mongoNav({ projectId, databaseId }).shell(),
    )
  },
  component: MongoDatabaseLayout,
})

function MongoDatabaseLayout() {
  const { projectId } = Route.useParams()

  if (!isCloudProfile()) {
    return <DatabaseTypeUnavailable projectId={projectId} />
  }

  return (
    <MongoShell>
      <Outlet />
    </MongoShell>
  )
}
