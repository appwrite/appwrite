import { useMemo, useState } from 'react'
import { createFileRoute } from '@tanstack/react-router'
import { DatabaseBranches } from '@/components/pages/projects/$projectId/databases/_components/DatabaseBranches'
import { useDatabaseAdminOperationsAccess } from '@/components/pages/projects/$projectId/databases/_components/DatabaseOperationsLockContext'
import { useMysqlDatabaseHeaderSlot } from '@/components/pages/projects/$projectId/databases/mysql/_components/MysqlDatabaseHeaderSlotContext'
import { prefetchMysqlShellData } from '@/components/pages/projects/$projectId/databases/mysql/mysql-tab-route-loader'
import { useDatabaseBranchParent } from '@/hooks/use-database-branch-parent'
import { useT } from '@/lib/i18n/translate'
import { MYSQL_DATABASE_TAB_LABELS } from '@/lib/mysql-database-routes'
import { useMysqlDatabase } from '@/lib/react-query/hooks'
import {
  databaseBranchesQueryOptions,
  useDatabaseBranches,
} from '@/lib/react-query/hooks/dedicated-database-branches'
import { pageTitle } from '@/lib/utils/page-title'

const ENGINE = 'mysql'

export const Route = createFileRoute(
  '/_public/projects/$projectId/databases/mysql/$databaseId/branches',
)({
  head: () => ({
    meta: [
      {
        title: pageTitle(MYSQL_DATABASE_TAB_LABELS.branches, 'Databases'),
      },
    ],
  }),
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return { database: null }

    const { projectId, databaseId } = params
    const { queryClient } = context

    const shellData = await prefetchMysqlShellData(
      queryClient,
      projectId,
      databaseId,
    )

    await queryClient
      .ensureQueryData(
        databaseBranchesQueryOptions(projectId, databaseId, ENGINE),
      )
      .catch(() => {
        /* optional prefetch */
      })

    return shellData
  },
  component: MysqlBranchesPage,
})

function MysqlBranchesPage() {
  const t = useT()
  const { projectId, databaseId } = Route.useParams()
  const { database } = useMysqlDatabase(projectId, databaseId)
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess()
  const { refetch, isFetching } = useDatabaseBranches(
    projectId,
    databaseId,
    ENGINE,
  )
  const [createOpen, setCreateOpen] = useState(false)
  const { createDisabledReason } = useDatabaseBranchParent(
    projectId,
    ENGINE,
    database,
  )

  const headerSlot = useMemo(
    () => ({
      createLabel: t('Create branch'),
      onCreate: () => setCreateOpen(true),
      createDisabled: !canWrite || createDisabledReason !== undefined,
      createDisabledTooltip: canWrite ? createDisabledReason : writeTooltip,
      showRefresh: true,
      onRefresh: () => void refetch(),
      isRefreshing: isFetching,
    }),
    [canWrite, createDisabledReason, isFetching, refetch, t, writeTooltip],
  )

  useMysqlDatabaseHeaderSlot(headerSlot)

  return (
    <DatabaseBranches
      projectId={projectId}
      databaseId={databaseId}
      engine={ENGINE}
      database={database}
      createOpen={createOpen}
      onCreateOpenChange={setCreateOpen}
    />
  )
}
