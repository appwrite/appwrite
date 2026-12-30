import { createFileRoute, redirect } from '@tanstack/react-router'
import { mongoNav } from '@/lib/mongo-database-routes'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/collections/$collectionId/',
)({
  beforeLoad: ({ params }) => {
    throw redirect({
      ...mongoNav({
        projectId: params.projectId,
        databaseId: params.databaseId,
      })
        .collection({ collectionId: params.collectionId })
        .documents(),
      replace: true,
    })
  },
})
