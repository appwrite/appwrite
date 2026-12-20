import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import { mongoIndexesQueryOptions } from '@/lib/react-query/hooks'
import { MongoIndexesView } from '@/components/pages/projects/$projectId/databases/mongo/MongoIndexesView'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/indexes',
)({
  head: ({ params }) => ({
    meta: [
      {
        title: pageTitle(
          normalizeMongoCollectionRouteId(params.collectionId),
          'Databases',
        ),
      },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const collection = normalizeMongoCollectionRouteId(params.collectionId)
    // A failed read shows on the page.
    await context.queryClient
      .ensureQueryData(
        mongoIndexesQueryOptions(
          params.projectId,
          params.databaseId,
          collection,
        ),
      )
      .catch(() => undefined)
  },
  component: MongoIndexesPage,
})

function MongoIndexesPage() {
  const { projectId, databaseId, collectionId } = Route.useParams()
  return (
    <MongoIndexesView
      key={collectionId}
      projectId={projectId}
      databaseId={databaseId}
      collection={normalizeMongoCollectionRouteId(collectionId)}
    />
  )
}
