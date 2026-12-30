import { createFileRoute } from '@tanstack/react-router'
import { View } from '@/components/pages/projects/$projectId/databases/mongo/settings/Replication'
import {
  mongoDatabaseQueryOptions,
  mongoDatabaseReplicasQueryOptions,
} from '@/lib/react-query/hooks'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/settings/replication',
)({
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return

    const { projectId, databaseId } = params
    const { queryClient } = context

    const database = await queryClient.ensureQueryData(
      mongoDatabaseQueryOptions(projectId, databaseId),
    )

    if ((database?.replicas ?? 0) > 0) {
      await queryClient
        .ensureQueryData(
          mongoDatabaseReplicasQueryOptions(projectId, databaseId),
        )
        .catch(() => {
          /* The replica set cards show the configured count without members */
        })
    }
  },
  component: View,
})
