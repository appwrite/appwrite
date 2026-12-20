import { createFileRoute, redirect } from '@tanstack/react-router'
import { MongoDatabaseSettingsLayout } from '@/components/pages/projects/$projectId/databases/mongo/settings/MongoDatabaseSettingsLayout'
import {
  MONGO_DATABASE_TAB_LABELS,
  mongoNav,
} from '@/lib/mongo-database-routes'
import {
  databaseSpecificationsQueryOptions,
  MONGO_DATABASE_SPECS_SOURCE,
  mongoDatabaseQueryOptions,
} from '@/lib/react-query/hooks'
import { canAccessMongoDatabaseSettings } from '@/lib/console-rbac-loader'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mongo/$databaseId/settings',
)({
  head: () => ({
    meta: [
      { title: pageTitle(MONGO_DATABASE_TAB_LABELS.settings, 'Databases') },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return

    const { projectId, databaseId } = params
    const { queryClient } = context

    const canAccess = await canAccessMongoDatabaseSettings(
      queryClient,
      projectId,
    )
    if (!canAccess) {
      throw redirect({
        ...mongoNav({ projectId, databaseId }).root(),
        replace: true,
      })
    }

    await Promise.all([
      queryClient.ensureQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId),
      ),
      queryClient.ensureQueryData(
        databaseSpecificationsQueryOptions(
          projectId,
          MONGO_DATABASE_SPECS_SOURCE,
        ),
      ),
    ]).catch(() => {
      /* Settings cards render without tier details when specs fail */
    })
  },
  component: MongoDatabaseSettingsLayout,
})
