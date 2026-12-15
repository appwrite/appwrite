import { createFileRoute, redirect } from '@tanstack/react-router'
import { View as MongoBackupsView } from '@/components/pages/projects/$projectId/databases/mongo/MongoBackups'
import {
  MONGO_DATABASE_TAB_LABELS,
  mongoNav,
} from '@/lib/mongo-database-routes'
import { pageTitle } from '@/lib/utils/page-title'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import {
  MONGO_BACKUPS_PAGE_SIZE,
  mongoBackupPoliciesQueryOptions,
  mongoBackupsQueryOptions,
  mongoLatestPolicyBackupsQueryOptions,
} from '@/lib/react-query/hooks'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/backups',
)({
  beforeLoad: ({ params }) => {
    if (!getActiveProfileFeatures().databaseBackups) {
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
      { title: pageTitle(MONGO_DATABASE_TAB_LABELS.backups, 'Databases') },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return
    const { projectId, databaseId } = params
    const { queryClient } = context
    await Promise.all([
      queryClient
        .ensureQueryData(mongoBackupPoliciesQueryOptions(projectId, databaseId))
        .then(({ policies }) =>
          queryClient.ensureQueryData(
            mongoLatestPolicyBackupsQueryOptions(
              projectId,
              databaseId,
              policies,
            ),
          ),
        ),
      queryClient.ensureQueryData(
        mongoBackupsQueryOptions(
          projectId,
          databaseId,
          0,
          MONGO_BACKUPS_PAGE_SIZE,
        ),
      ),
    ]).catch(() => {
      /* Backups still render with per-query error states */
    })
  },
  component: MongoBackupsPage,
})

function MongoBackupsPage() {
  const { projectId, databaseId } = Route.useParams()
  return <MongoBackupsView projectId={projectId} databaseId={databaseId} />
}
