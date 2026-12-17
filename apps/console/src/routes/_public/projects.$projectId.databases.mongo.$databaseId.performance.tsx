import { createFileRoute } from '@tanstack/react-router'
import { MongoPerformance } from '@/components/pages/projects/$projectId/databases/mongo/MongoPerformance'
import { MONGO_DATABASE_TAB_LABELS } from '@/lib/mongo-database-routes'
import { isMongoExecutionCommand } from '@/lib/mongo/commands'
import { mongoProfilerStatusQueryOptions } from '@/lib/react-query/hooks/mongo-collections'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/performance',
)({
  head: () => ({
    meta: [
      { title: pageTitle(MONGO_DATABASE_TAB_LABELS.performance, 'Databases') },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined' || !isMongoExecutionCommand('profile'))
      return
    // A failed read shows on the page.
    await context.queryClient
      .ensureQueryData(
        mongoProfilerStatusQueryOptions(params.projectId, params.databaseId),
      )
      .catch(() => undefined)
  },
  component: MongoPerformancePage,
})

function MongoPerformancePage() {
  const { projectId, databaseId } = Route.useParams()
  return <MongoPerformance projectId={projectId} databaseId={databaseId} />
}
