import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import { MongoAggregationsView } from '@/components/pages/projects/$projectId/databases/mongo/MongoAggregationsView'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/aggregations',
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
  component: MongoAggregationsPage,
})

function MongoAggregationsPage() {
  const { projectId, databaseId, collectionId } = Route.useParams()
  return (
    <MongoAggregationsView
      key={collectionId}
      projectId={projectId}
      databaseId={databaseId}
      collection={normalizeMongoCollectionRouteId(collectionId)}
    />
  )
}
