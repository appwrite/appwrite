import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import { MongoCollectionSettingsView } from '@/components/pages/projects/$projectId/databases/mongo/MongoCollectionSettingsView'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/settings',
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
  component: MongoCollectionSettingsPage,
})

function MongoCollectionSettingsPage() {
  const { projectId, databaseId, collectionId } = Route.useParams()
  return (
    <MongoCollectionSettingsView
      key={collectionId}
      projectId={projectId}
      databaseId={databaseId}
      collection={normalizeMongoCollectionRouteId(collectionId)}
    />
  )
}
