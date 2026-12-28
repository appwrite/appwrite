import { createFileRoute } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { normalizeMongoCollectionRouteId } from '@/lib/mongo-database-routes'
import {
  mongoCollectionStatsQueryOptions,
  mongoCollectionsQueryOptions,
} from '@/lib/react-query/hooks'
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
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId, databaseId } = params
    const collection = normalizeMongoCollectionRouteId(params.collectionId)
    // Stats read differently for views, so they wait for the collection's
    // type. A failed read shows on the page.
    try {
      const collections = await context.queryClient.ensureQueryData(
        mongoCollectionsQueryOptions(projectId, databaseId),
      )
      const type = collections.find((item) => item.name === collection)?.type
      if (!type) return
      await context.queryClient.ensureQueryData(
        mongoCollectionStatsQueryOptions(
          projectId,
          databaseId,
          collection,
          type,
        ),
      )
    } catch {
      /* the page shows the error */
    }
  },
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
