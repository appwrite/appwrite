import { createFileRoute, redirect } from '@tanstack/react-router'
import { MongoCollectionLayout } from '@/components/pages/projects/$projectId/databases/mongo/MongoCollectionLayout'
import { mongoNav } from '@/lib/mongo-database-routes'
import { mongoCollectionsQueryOptions } from '@/lib/react-query/hooks'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId',
)({
  beforeLoad: ({ params }) => {
    if (params.collectionId === '-') {
      throw redirect({
        ...mongoNav({
          projectId: params.projectId,
          databaseId: params.databaseId,
        }).root(),
        replace: true,
      })
    }
  },
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    try {
      await context.queryClient.ensureQueryData(
        mongoCollectionsQueryOptions(params.projectId, params.databaseId),
      )
    } catch {
      /* the page shows the error */
    }
  },
  component: MongoCollectionLayout,
})
