import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import { mongoSchemaQueryOptions } from '@/lib/react-query/hooks'
import { MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE } from '@/lib/mongo/schema'
import { MongoSchemaView } from '@/components/pages/projects/$projectId/databases/mongo/MongoSchemaView'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/schema',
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
    // The view's first sample: default size, no filter, first run. A failed
    // read shows on the page.
    await context.queryClient
      .ensureQueryData(
        mongoSchemaQueryOptions(
          params.projectId,
          params.databaseId,
          collection,
          MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE,
          {},
          0,
        ),
      )
      .catch(() => undefined)
  },
  component: MongoSchemaPage,
})

function MongoSchemaPage() {
  const { projectId, databaseId, collectionId } = Route.useParams()
  return (
    <MongoSchemaView
      key={collectionId}
      projectId={projectId}
      databaseId={databaseId}
      collection={normalizeMongoCollectionRouteId(collectionId)}
    />
  )
}
