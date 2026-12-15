/**
 * React Query hooks for MongoDB dedicated database backups.
 */

import {
  useMutation,
  useQuery,
  useQueryClient,
  queryOptions,
  keepPreviousData,
  type QueryClient,
} from '@tanstack/react-query'
import { Query } from '@appwrite.io/console' // pragma: allowlist secret
import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { sdk } from '@/lib/appwrite/sdk' // pragma: allowlist secret
import { DEFAULT_STALE_TIME, GRID_DEFAULT_PAGE_SIZE } from './constants'
import { refetchProjectDatabaseLists } from './databases'
import {
  DEDICATED_BACKUPS_POLL_INTERVAL_MS,
  dedicatedBackupPoliciesQueryOptions,
  fetchDedicatedBackupPolicies,
  fetchDedicatedLatestPolicyBackups,
} from './dedicated-database-backups'
import { mongoDatabaseQueryOptions } from './mongo-databases'

export const MONGO_BACKUPS_PAGE_SIZE = GRID_DEFAULT_PAGE_SIZE

/** How often the list refetches while a backup is queued or running. */
const MONGO_BACKUPS_POLL_INTERVAL_MS = 10_000

export async function fetchMongoBackupPolicies(
  projectId: string,
  databaseId: string,
): Promise<Models.BackupPolicyList> {
  return fetchDedicatedBackupPolicies(projectId, databaseId, 'mongodb')
}

export async function fetchMongoBackups(
  projectId: string,
  databaseId: string,
  page: number = 0,
  limit: number = MONGO_BACKUPS_PAGE_SIZE,
): Promise<Models.DedicatedDatabaseBackupList> {
  if (!projectId || !databaseId) {
    return { backups: [], total: 0 }
  }

  const projectSdk = sdk.forProject(projectId)
  return projectSdk.mongo.listBackups({
    databaseId,
    queries: [
      Query.limit(limit),
      Query.offset(page * limit),
      Query.orderDesc('$createdAt'),
    ],
  })
}

export function mongoBackupPoliciesQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return dedicatedBackupPoliciesQueryOptions(projectId, databaseId, 'mongodb')
}

export function mongoBackupsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  page: number = 0,
  limit: number = MONGO_BACKUPS_PAGE_SIZE,
) {
  return queryOptions({
    queryKey: ['mongo-backups', 'project', projectId, databaseId, page, limit],
    queryFn: () => fetchMongoBackups(projectId!, databaseId!, page, limit),
    enabled: !!projectId && !!databaseId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    // Follow backups that are queued or running until they finish.
    refetchInterval: (query) =>
      query.state.data?.backups.some(
        (backup) => backup.status === 'pending' || backup.status === 'running',
      )
        ? MONGO_BACKUPS_POLL_INTERVAL_MS
        : false,
    gcTime: projectId && databaseId ? 5 * 60 * 1000 : 0,
  })
}

/** Each policy's latest restorable backup, whichever page it is on. */
export function mongoLatestPolicyBackupsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  policies: Pick<Models.BackupPolicy, '$id' | '$createdAt'>[],
) {
  return queryOptions({
    // Under the backups key, so whatever refetches backups refetches this.
    queryKey: [
      'mongo-backups',
      'project',
      projectId,
      databaseId,
      'latest',
      policies.map((policy) => policy.$id),
    ],
    queryFn: () =>
      fetchDedicatedLatestPolicyBackups(
        projectId!,
        databaseId!,
        'mongodb',
        policies,
      ),
    enabled: !!projectId && !!databaseId && policies.length > 0,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    // A new policy keeps the others' backups shown while this refetches.
    placeholderData: keepPreviousData,
    // Follow a policy's backup that is queued or running until it finishes.
    refetchInterval: (query) =>
      query.state.data?.inFlight ? DEDICATED_BACKUPS_POLL_INTERVAL_MS : false,
    gcTime: projectId && databaseId ? 5 * 60 * 1000 : 0,
  })
}

export function useMongoBackupPolicies(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useQuery(mongoBackupPoliciesQueryOptions(projectId, databaseId))
}

export function useMongoBackups(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  page: number = 0,
  limit: number = MONGO_BACKUPS_PAGE_SIZE,
) {
  return useQuery(mongoBackupsQueryOptions(projectId, databaseId, page, limit))
}

export function useMongoLatestPolicyBackups(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  policies: Pick<Models.BackupPolicy, '$id' | '$createdAt'>[],
) {
  return useQuery(
    mongoLatestPolicyBackupsQueryOptions(projectId, databaseId, policies),
  )
}

// --------------------------------------------------------------- mutations --

export type MongoBackupPolicyInput = {
  policyId: string
  name: string
  schedule: string
  retention: number
  enabled?: boolean
}

export type UpdateMongoBackupPolicyInput = {
  policyId: string
  name?: string
  schedule?: string
  retention?: number
  enabled?: boolean
}

/**
 * Where a backup is restored. The API rejects `clone` for MongoDB, so a backup
 * is restored in place or onto a separate database (`copy`): a new one the API
 * provisions, or `targetDatabaseId`.
 */
export type MongoBackupRestorationInput = {
  backupId: string
  restoreMode: 'in_place' | 'copy'
  targetDatabaseId?: string
  targetName?: string
}

async function refetchMongoBackupPolicies(
  queryClient: QueryClient,
  projectId: string,
  databaseId: string,
) {
  await queryClient.refetchQueries({
    queryKey: mongoBackupPoliciesQueryOptions(projectId, databaseId).queryKey,
  })
}

async function refetchMongoBackups(
  queryClient: QueryClient,
  projectId: string,
  databaseId: string,
) {
  await queryClient.refetchQueries({
    queryKey: ['mongo-backups', 'project', projectId, databaseId],
  })
}

export function useCreateMongoBackupPolicies(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    /**
     * Fails only when no policy was created. When some were, it resolves
     * with the first failure, since sending the same policies again would
     * create those twice.
     */
    mutationFn: async (
      policies: MongoBackupPolicyInput[],
    ): Promise<{ created: number; failure: unknown }> => {
      const mongo = sdk.forProject(projectId!).mongo
      const results = await Promise.allSettled(
        policies.map((policy) =>
          mongo.createBackupPolicy({
            databaseId: databaseId!,
            policyId: policy.policyId,
            name: policy.name,
            schedule: policy.schedule,
            retention: policy.retention,
            enabled: policy.enabled ?? true,
          }),
        ),
      )
      const created = results.filter(
        (result) => result.status === 'fulfilled',
      ).length
      const failed = results.find((result) => result.status === 'rejected')
      if (failed && created === 0) throw failed.reason
      return { created, failure: failed?.reason ?? null }
    },
    onSettled: async () => {
      if (!projectId || !databaseId) return
      await refetchMongoBackupPolicies(queryClient, projectId, databaseId)
    },
  })
}

export function useUpdateMongoBackupPolicy(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ policyId, ...changes }: UpdateMongoBackupPolicyInput) =>
      sdk.forProject(projectId!).mongo.updateBackupPolicy({
        databaseId: databaseId!,
        policyId,
        ...changes,
      }),
    onSuccess: async () => {
      if (!projectId || !databaseId) return
      await refetchMongoBackupPolicies(queryClient, projectId, databaseId)
    },
  })
}

export function useDeleteMongoBackupPolicy(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (policyId: string) =>
      sdk.forProject(projectId!).mongo.deleteBackupPolicy({
        databaseId: databaseId!,
        policyId,
      }),
    onSuccess: async () => {
      if (!projectId || !databaseId) return
      await refetchMongoBackupPolicies(queryClient, projectId, databaseId)
    },
  })
}

/** On-demand (manual) backup, kept until it is deleted. */
export function useCreateMongoBackup(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () =>
      sdk
        .forProject(projectId!)
        .mongo.createBackup({ databaseId: databaseId! }),
    onSuccess: async () => {
      if (!projectId || !databaseId) return
      await refetchMongoBackups(queryClient, projectId, databaseId)
    },
  })
}

export function useDeleteMongoBackups(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async (backupIds: string[]) => {
      const mongo = sdk.forProject(projectId!).mongo
      // Every delete runs to the end, so one failure leaves no others
      // unfinished; the list refetches either way.
      const results = await Promise.allSettled(
        backupIds.map((backupId) =>
          mongo.deleteBackup({ databaseId: databaseId!, backupId }),
        ),
      )
      const failed = results.find((result) => result.status === 'rejected')
      if (failed) throw failed.reason
    },
    onSettled: async () => {
      if (!projectId || !databaseId) return
      await refetchMongoBackups(queryClient, projectId, databaseId)
    },
  })
}

/**
 * Restore a backup in place or onto another database. Point-in-time restores
 * go through the shared `RestorePitr` dialog, which posts to the same
 * `/v1/mongo/{databaseId}/restorations` endpoint with `type: 'pitr'`.
 */
export function useCreateMongoBackupRestoration(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({
      backupId,
      restoreMode,
      targetDatabaseId,
      targetName,
    }: MongoBackupRestorationInput) =>
      sdk.forProject(projectId!).mongo.createRestoration({
        databaseId: databaseId!,
        type: 'backup',
        backupId,
        restoreMode,
        ...(restoreMode === 'copy' && targetDatabaseId
          ? { targetDatabaseId }
          : {}),
        ...(restoreMode === 'copy' && !targetDatabaseId && targetName
          ? { targetName }
          : {}),
      }),
    onSuccess: async () => {
      if (!projectId || !databaseId) return
      await Promise.all([
        queryClient.refetchQueries({
          queryKey: mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        }),
        queryClient.refetchQueries({
          queryKey: [
            'dedicated-restorations',
            'project',
            projectId,
            databaseId,
          ],
        }),
        refetchMongoBackups(queryClient, projectId, databaseId),
        refetchProjectDatabaseLists(queryClient, projectId),
      ])
    },
  })
}
