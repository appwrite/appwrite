import { createFileRoute, redirect } from '@tanstack/react-router'
import { pageTitle } from '@/lib/utils/page-title'
import { mongoNav } from '@/lib/mongo-database-routes'
import {
  mongoCollectionsQueryOptions,
  mongoDatabaseQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks'
import type { MongoCollectionInfo } from '@/lib/mongo/commands'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/',
)({
  head: () => ({ meta: [{ title: pageTitle('MongoDB', 'Databases') }] }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return

    const { projectId, databaseId } = params
    const { queryClient } = context

    await queryClient.ensureQueryData(projectQueryOptions(projectId))
    await queryClient.ensureQueryData(
      mongoDatabaseQueryOptions(projectId, databaseId),
    )

    // Open the first collection, as the Data Explorer does; with none, the shell.
    let collections: MongoCollectionInfo[] = []
    try {
      collections = await queryClient.ensureQueryData(
        mongoCollectionsQueryOptions(projectId, databaseId),
      )
    } catch {
      /* the shell still opens when the collection list is unavailable */
    }

    const first = [...collections].sort((a, b) =>
      a.name.localeCompare(b.name),
    )[0]
    const nav = mongoNav({ projectId, databaseId })
    if (first) {
      throw redirect({
        ...nav.collection({ collectionId: first.name }).documents(),
        replace: true,
      })
    }
    throw redirect({ ...nav.shell(), replace: true })
  },
})
