import { createFileRoute, redirect } from '@tanstack/react-router'
import { MongoMonitor } from '@/components/pages/projects/$projectId/databases/mongo/MongoMonitor'
import {
  MONGO_DATABASE_TAB_LABELS,
  mongoNav,
} from '@/lib/mongo-database-routes'
import { pageTitle } from '@/lib/utils/page-title'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import {
  isMongoExecutionCommand,
  MONGO_OPERATIONS_AVAILABLE,
} from '@/lib/mongo/commands'
import {
  mongoCurrentOpsQueryOptions,
  mongoDatabaseStatsQueryOptions,
} from '@/lib/react-query/hooks/mongo-collections'
import {
  mongoCollectionActivityQueryOptions,
  mongoServerQueryOptions,
} from '@/lib/react-query/hooks/mongo-metrics'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/monitor',
)({
  beforeLoad: ({ params }) => {
    if (!getActiveProfileFeatures().usageStats) {
      throw redirect({
        ...mongoNav({
          projectId: params.projectId,
          databaseId: params.databaseId,
        }).shell(),
        replace: true,
      })
    }
  },
  head: () => ({
    meta: [
      {
        title: pageTitle(MONGO_DATABASE_TAB_LABELS.monitor, 'Databases'),
      },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId, databaseId } = params
    const { queryClient } = context
    // One `$collStats` per collection: the rankings fill in on the page.
    void queryClient
      .prefetchQuery(mongoCollectionActivityQueryOptions(projectId, databaseId))
      .catch(() => undefined)
    // `ensureQueryData` ignores `enabled`, so reads the API refuses are left
    // out here.
    await Promise.all([
      MONGO_OPERATIONS_AVAILABLE
        ? queryClient.ensureQueryData({
            ...mongoCurrentOpsQueryOptions(projectId, databaseId, {
              idle: true,
              refetchInterval: false,
            }),
            revalidateIfStale: true,
          })
        : null,
      queryClient.ensureQueryData(
        mongoDatabaseStatsQueryOptions(projectId, databaseId),
      ),
      isMongoExecutionCommand('hello')
        ? queryClient.ensureQueryData(
            mongoServerQueryOptions(projectId, databaseId),
          )
        : null,
    ]).catch(() => {
      /* Monitor still renders with per-query error states */
    })
  },
  component: MongoMonitorPage,
})

function MongoMonitorPage() {
  const { projectId, databaseId } = Route.useParams()
  return <MongoMonitor projectId={projectId} databaseId={databaseId} />
}
