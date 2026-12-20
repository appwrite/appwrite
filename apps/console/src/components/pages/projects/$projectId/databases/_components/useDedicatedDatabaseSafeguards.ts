import { useMemo } from 'react'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { planSupportsDedicatedDatabases } from '@/lib/databases/dedicated-database-plan'
import {
  getDedicatedDatabaseSafeguardGaps,
  type DedicatedDatabaseSafeguard,
} from '@/lib/databases/dedicated-database-safeguards'
import { isDedicatedDatabaseReady } from '@/lib/databases/dedicated-database-status'
import {
  useMongoBackupPolicies,
  useMysqlBackupPolicies,
  useOrganizationPlan,
  usePostgresBackupPolicies,
  useProject,
} from '@/lib/react-query/hooks'

type SafeguardedDatabase = {
  status?: string | null
  replicas?: number | null
  pitr?: boolean | null
}

type UseDedicatedDatabaseSafeguardsInput = {
  projectId: string
  databaseId: string
  database: SafeguardedDatabase | null | undefined
  engine: 'postgresql' | 'mysql' | 'mongodb'
}

/**
 * The protections a ready PostgreSQL, MySQL or MongoDB database is missing, on a plan
 * that can add them. Empty otherwise. The banner and the nav warnings read
 * this, so they always agree.
 */
export function useDedicatedDatabaseSafeguards({
  projectId,
  databaseId,
  database,
  engine,
}: UseDedicatedDatabaseSafeguardsInput) {
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { plan } = useOrganizationPlan(project?.teamId)

  const ready = isDedicatedDatabaseReady(database?.status)
  const backupsSupported = features.databaseBackups && ready
  const postgresPolicies = usePostgresBackupPolicies(
    backupsSupported && engine === 'postgresql' ? projectId : null,
    databaseId,
  )
  const mysqlPolicies = useMysqlBackupPolicies(
    backupsSupported && engine === 'mysql' ? projectId : null,
    databaseId,
  )
  const mongoPolicies = useMongoBackupPolicies(
    backupsSupported && engine === 'mongodb' ? projectId : null,
    databaseId,
  )
  const policies =
    engine === 'postgresql'
      ? postgresPolicies
      : engine === 'mysql'
        ? mysqlPolicies
        : mongoPolicies
  const backupPolicyCount =
    backupsSupported && policies.isSuccess
      ? (policies.data?.policies.length ?? 0)
      : null

  const supported = ready && planSupportsDedicatedDatabases(plan) === true
  const replicas = database?.replicas
  const pitr = database?.pitr
  const gaps = useMemo<DedicatedDatabaseSafeguard[]>(
    () =>
      supported
        ? getDedicatedDatabaseSafeguardGaps({ replicas, pitr }, backupPolicyCount)
        : [],
    [supported, replicas, pitr, backupPolicyCount],
  )

  return { gaps, plan }
}
