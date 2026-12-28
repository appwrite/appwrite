import { createFileRoute } from '@tanstack/react-router'
import { z } from 'zod'
import { pageTitle } from '@/lib/utils/page-title'
import { MONGO_DATABASE_TAB_LABELS } from '@/lib/mongo-database-routes'
import { MongoShellPage } from '@/components/pages/projects/$projectId/databases/mongo/MongoShellPage'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/shell',
)({
  validateSearch: z.object({
    /** Start the shell on this collection (`db.<collection>`). */
    collection: z.string().optional().catch(undefined),
  }),
  head: () => ({
    meta: [{ title: pageTitle(MONGO_DATABASE_TAB_LABELS.shell, 'Databases') }],
  }),
  component: MongoShellRoute,
})

function MongoShellRoute() {
  const { projectId, databaseId } = Route.useParams()
  const { collection } = Route.useSearch()
  return (
    <MongoShellPage
      projectId={projectId}
      databaseId={databaseId}
      collection={collection}
    />
  )
}
