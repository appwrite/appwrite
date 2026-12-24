/**
 * Engine-agnostic backup and backup policy helpers for native dedicated databases.
 * Pass the database `engine` string; this module does not assume Postgres or MySQL.
 */

import { useQuery, queryOptions } from '@tanstack/react-query'
import { Query } from '@appwrite.io/console' // pragma: allowlist secret
import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { sdk } from '@/lib/appwrite/sdk' // pragma: allowlist secret
import { dedicatedEngineService } from '@/lib/databases/dedicated-engine'
import { DEFAULT_STALE_TIME } from './constants'

/** How often backups refetch while one of them is queued or running. */
export const DEDICATED_BACKUPS_POLL_INTERVAL_MS = 10_000

/** Backups read per request when looking up each policy's latest backup. */
const LATEST_POLICY_BACKUPS_PAGE_SIZE = 100

/** Whether a backup is queued or running, so its status will still change. */
export function isDedicatedBackupInFlight(
  backup: Pick<Models.DedicatedDatabaseBackup, 'status'>,
): boolean {
  return backup.status === 'pending' || backup.status === 'running'
}

/** Whether a backup finished, so it can be restored. */
export function isDedicatedBackupRestorable(
  backup: Pick<Models.DedicatedDatabaseBackup, 'status'>,
): boolean {
  return backup.status === 'completed' || backup.status === 'verified'
}

export type DedicatedLatestPolicyBackups = {
  /** Each policy's latest restorable backup, by policy ID. */
  backups: Record<string, Models.DedicatedDatabaseBackup>
  /** Whether a policy has a backup queued or running after that one. */
  inFlight: boolean
}

/**
 * Each policy's latest restorable backup. Backups cannot be filtered by
 * policy, so this reads them newest first until every policy has one, or the
 * backups are older than the policy, which cannot have taken them. Exported
 * for unit tests.
 */
export async function findLatestPolicyBackups(
  policies: Pick<Models.BackupPolicy, '$id' | '$createdAt'>[],
  load: (
    cursor: string | null,
    limit: number,
  ) => Promise<Models.DedicatedDatabaseBackup[]>,
): Promise<DedicatedLatestPolicyBackups> {
  const backups: Record<string, Models.DedicatedDatabaseBackup> = {}
  let inFlight = false
  // Policies without a backup yet, with when each was created.
  const unresolved = new Map(
    policies.map((policy) => [policy.$id, Date.parse(policy.$createdAt)]),
  )
  let cursor: string | null = null

  while (unresolved.size > 0) {
    const page = await load(cursor, LATEST_POLICY_BACKUPS_PAGE_SIZE)
    for (const backup of page) {
      const createdAt = Date.parse(backup.$createdAt)
      for (const [policyId, policyCreatedAt] of unresolved) {
        if (createdAt < policyCreatedAt) unresolved.delete(policyId)
      }
      const policyId = backup.policyId
      if (!policyId || !unresolved.has(policyId)) continue
      if (isDedicatedBackupRestorable(backup)) {
        backups[policyId] = backup
        unresolved.delete(policyId)
      } else if (isDedicatedBackupInFlight(backup)) {
        inFlight = true
      }
    }
    if (page.length < LATEST_POLICY_BACKUPS_PAGE_SIZE) break
    cursor = page[page.length - 1].$id
  }

  return { backups, inFlight }
}

/** Each policy's latest restorable backup on a native dedicated database. */
export async function fetchDedicatedLatestPolicyBackups(
  projectId: string,
  databaseId: string,
  engine: string | null | undefined,
  policies: Pick<Models.BackupPolicy, '$id' | '$createdAt'>[],
): Promise<DedicatedLatestPolicyBackups> {
  const service = dedicatedEngineService(sdk.forProject(projectId), engine)
  return findLatestPolicyBackups(policies, async (cursor, limit) => {
    const { backups } = await service.listBackups({
      databaseId,
      queries: [
        Query.orderDesc('$createdAt'),
        Query.limit(limit),
        ...(cursor ? [Query.cursorAfter(cursor)] : []),
      ],
      total: false,
    })
    return backups
  })
}

function normalizeDedicatedEngine(
  engine: string | null | undefined,
): string {
  const normalized = (engine ?? '').toLowerCase().trim()
  if (normalized === 'mongodb' || normalized === 'mongo') return 'mongodb'
  if (normalized === 'mysql' || normalized === 'mariadb') return 'mysql'
  return 'postgresql'
}

/** Backup policies for a native dedicated database (any engine). */
export async function fetchDedicatedBackupPolicies(
  projectId: string,
  databaseId: string,
  engine?: string | null,
): Promise<Models.BackupPolicyList> {
  if (!projectId || !databaseId) {
    return { policies: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  return dedicatedEngineService(projectSdk, engine).listBackupPolicies({
    databaseId,
    queries: [Query.orderDesc('$createdAt')],
  })
}

export function dedicatedBackupPoliciesQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine?: string | null,
) {
  const normalizedEngine = normalizeDedicatedEngine(engine)
  return queryOptions({
    queryKey: [
      'dedicated-backup-policies',
      'project',
      projectId,
      databaseId,
      normalizedEngine,
    ],
    queryFn: () =>
      fetchDedicatedBackupPolicies(projectId!, databaseId!, normalizedEngine),
    enabled: !!projectId && !!databaseId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && databaseId ? 5 * 60 * 1000 : 0,
  })
}

export function useDedicatedBackupPolicies(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  engine?: string | null,
) {
  return useQuery(
    dedicatedBackupPoliciesQueryOptions(projectId, databaseId, engine),
  )
}
