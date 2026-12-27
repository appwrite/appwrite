import { createFileRoute } from '@tanstack/react-router'
import {
  MongoConnectionDetails,
  MongoConnectionsUnavailable,
} from '@/components/pages/projects/$projectId/databases/mongo/MongoConnectionDetails'
import { MONGO_OPERATIONS_AVAILABLE } from '@/lib/mongo/commands'
import { mongoConnectionsQueryOptions } from '@/lib/react-query/hooks/mongo-metrics'
import { MONGO_DATABASE_TAB_LABELS } from '@/lib/mongo-database-routes'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/connections',
)({
  head: () => ({
    meta: [
      {
        title: pageTitle(MONGO_DATABASE_TAB_LABELS.connections, 'Databases'),
      },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined' || !MONGO_OPERATIONS_AVAILABLE) return
    // A failed read shows on the page.
    await context.queryClient
      .ensureQueryData({
        ...mongoConnectionsQueryOptions(params.projectId, params.databaseId),
        revalidateIfStale: true,
      })
      .catch(() => undefined)
  },
  component: MongoConnectionsPage,
})

function MongoConnectionsPage() {
  const { projectId, databaseId } = Route.useParams()
  if (!MONGO_OPERATIONS_AVAILABLE) return <MongoConnectionsUnavailable />
  return (
    <MongoConnectionDetails projectId={projectId} databaseId={databaseId} />
  )
}
