/**
 * Mongo-native wrappers around dedicated-database replication hooks.
 * Prefer `dedicated-database-replication` for new call sites that are
 * engine-agnostic or product-owned.
 */

import { useMutation, useQueryClient } from '@tanstack/react-query'
import { requireOperationalDatabase } from '@/lib/databases/dedicated-database-write-lock'
import {
  dedicatedDatabaseReplicasQueryOptions,
  fetchDedicatedDatabaseReplicas,
  useDedicatedDatabaseReplicas,
  createDedicatedDatabaseFailover,
  updateDedicatedDatabaseHa,
} from './dedicated-database-replication'
import { refetchProjectDatabaseLists } from './databases'
import { mongoDatabaseQueryOptions } from './mongo-databases'

const MONGO_SOURCE = { type: 'engine' as const, engine: 'mongodb' }

export async function fetchMongoDatabaseReplicas(
  projectId: string,
  databaseId: string,
) {
  return fetchDedicatedDatabaseReplicas(projectId, databaseId, MONGO_SOURCE)
}

export function mongoDatabaseReplicasQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  enabled = true,
  refetchInterval?: number | false,
) {
  return dedicatedDatabaseReplicasQueryOptions(
    projectId,
    databaseId,
    MONGO_SOURCE,
    enabled,
    refetchInterval,
  )
}

export function useMongoDatabaseReplicas(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  enabled = true,
  refetchInterval?: number | false,
) {
  return useDedicatedDatabaseReplicas(
    projectId,
    databaseId,
    MONGO_SOURCE,
    enabled,
    refetchInterval,
  )
}

export async function createMongoDatabaseFailover(
  projectId: string,
  databaseId: string,
  targetReplicaId: string,
) {
  return createDedicatedDatabaseFailover(
    projectId,
    databaseId,
    MONGO_SOURCE,
    targetReplicaId,
  )
}

/** Replica set member changes refresh the database, its members and lists. */
async function syncMongoReplicationCaches(
  queryClient: ReturnType<typeof useQueryClient>,
  projectId: string,
  databaseId: string,
) {
  await Promise.all([
    queryClient.invalidateQueries({
      queryKey: [
        'dedicated-database-replicas',
        'project',
        projectId,
        databaseId,
      ],
    }),
    queryClient.invalidateQueries({
      queryKey: ['database', 'project', projectId, databaseId],
    }),
    refetchProjectDatabaseLists(queryClient, projectId),
  ])
}

/**
 * Step the current primary down and elect `targetReplicaId` (a secondary of
 * the replica set) as the new primary.
 */
export function useCreateMongoDatabaseFailover(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ targetReplicaId }: { targetReplicaId: string }) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return createMongoDatabaseFailover(
        projectId!,
        databaseId!,
        targetReplicaId,
      )
    },
    onSuccess: async (database) => {
      if (!projectId || !databaseId) return
      queryClient.setQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        database,
      )
      await syncMongoReplicationCaches(queryClient, projectId, databaseId)
    },
  })
}

export type UpdateMongoDatabaseReplicationInput = {
  /** Secondaries in the replica set, on top of the primary. */
  replicas?: number
  /** Default write concern: `async` (w: 1), `sync` (one secondary) or `quorum` (majority). */
  syncMode?: string
}

export function useUpdateMongoDatabaseReplication(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (input: UpdateMongoDatabaseReplicationInput) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return updateDedicatedDatabaseHa(
        projectId!,
        databaseId!,
        MONGO_SOURCE,
        input,
      )
    },
    onSuccess: async (database) => {
      if (!projectId || !databaseId) return
      queryClient.setQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        database,
      )
      await syncMongoReplicationCaches(queryClient, projectId, databaseId)
    },
  })
}
