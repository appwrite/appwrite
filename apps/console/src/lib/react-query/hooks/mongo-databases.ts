/**
 * React Query hooks for dedicated MongoDB databases: the database document,
 * its settings mutations and the command execution every data view uses.
 */

import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query'
import { Query } from '@appwrite.io/console' // pragma: allowlist secret
import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { sdk } from '@/lib/appwrite/sdk' // pragma: allowlist secret
import {
  invalidateDatabaseModel,
  refetchProjectDatabaseLists,
} from './databases'
import {
  mapDedicatedDatabaseCredentials,
  resetDedicatedDatabaseCredentials,
  type DedicatedDatabaseCredentials,
} from '@/lib/databases/dedicated-engine'
import { DEFAULT_STALE_TIME } from './constants'
import { syncDedicatedDatabasePitrCachesAfterUpdate } from './dedicated-database-pitr'
import { requireOperationalDatabase } from '@/lib/databases/dedicated-database-write-lock'
import { isMongoEngine } from '@/lib/databases/native-database-engines'
import {
  isEJsonObject,
  numberValue,
  toCanonical,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import {
  assertMongoExecutionCommand,
  type MongoCommand,
} from '@/lib/mongo/commands'

export { isMongoEngine }

async function fetchMongoDatabaseFromList(
  projectId: string,
  databaseId: string,
): Promise<Models.DedicatedDatabase | null> {
  const response = await sdk.forProject(projectId).mongo.list({
    queries: [Query.equal('$id', databaseId), Query.limit(1)],
  })
  return response.databases?.find((db) => db.$id === databaseId) ?? null
}

export async function fetchMongoDatabase(
  projectId: string,
  databaseId: string,
): Promise<Models.DedicatedDatabase | null> {
  if (!projectId || !databaseId) return null
  try {
    const database = await sdk.forProject(projectId).mongo.get({ databaseId })
    if (database?.$id) return database
  } catch {
    /* fall back to list */
  }

  try {
    return await fetchMongoDatabaseFromList(projectId, databaseId)
  } catch {
    return null
  }
}

export function mongoDatabaseQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['mongo-database', 'project', projectId, databaseId],
    queryFn: () => fetchMongoDatabase(projectId!, databaseId!),
    enabled: !!projectId && !!databaseId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && databaseId ? 5 * 60 * 1000 : 0,
  })
}

export function useMongoDatabase(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const { data, isLoading, error, refetch, isFetching } = useQuery(
    mongoDatabaseQueryOptions(projectId, databaseId),
  )
  return { database: data ?? null, isLoading, error, refetch, isFetching }
}

/**
 * The database name inside the server: the connection string's path, which
 * Cloud derives from the database ID (dots become underscores).
 */
export function mongoDatabaseName(
  database: Models.DedicatedDatabase | null | undefined,
): string {
  if (!database) return ''
  try {
    const name = mapDedicatedDatabaseCredentials(database).database
    if (name) return name
  } catch {
    /* fall back to the ID */
  }
  return database.$id.replace(/\./g, '_')
}

// ------------------------------------------------------------- executions --

export type MongoExecution = Models.DedicatedDatabaseExecution & {
  rows: EJsonObject[]
}

/**
 * Run one database command; rows come back as canonical Extended JSON. A
 * command the API refuses throws `MongoCommandUnavailableError` without a
 * request.
 */
export async function executeMongoCommand(
  projectId: string,
  databaseId: string,
  command: MongoCommand,
  timeoutSeconds?: number,
): Promise<MongoExecution> {
  assertMongoExecutionCommand(command)
  // One `runCommand` document as canonical Extended JSON, which keeps every
  // BSON type on the way in. The API reads `maxTimeMS` only as a plain number
  // and puts its own limit in place of anything else.
  const document = toCanonical(command) as EJsonObject
  const maxTimeMS = numberValue(document.maxTimeMS)
  if (maxTimeMS !== null) document.maxTimeMS = maxTimeMS
  const execution = await sdk.forProject(projectId).mongo.createExecution({
    databaseId,
    command: document,
    timeoutSeconds,
  })
  return {
    ...execution,
    rows: (execution.rows ?? []).filter(isEJsonObject) as EJsonObject[],
  }
}

/** Documents of a cursor command (`find`, `aggregate`, `listIndexes`, …). */
export async function runMongoCursor(
  projectId: string,
  databaseId: string,
  command: MongoCommand,
): Promise<EJsonObject[]> {
  return (await executeMongoCommand(projectId, databaseId, command)).rows
}

/** The reply document of a command that returns no cursor. */
export async function runMongoCommand(
  projectId: string,
  databaseId: string,
  command: MongoCommand,
): Promise<EJsonObject> {
  return (
    (await executeMongoCommand(projectId, databaseId, command)).rows[0] ?? {}
  )
}

// ------------------------------------------------------------- credentials --

export async function fetchMongoDatabaseCredentials(
  projectId: string,
  databaseId: string,
): Promise<DedicatedDatabaseCredentials> {
  const database = await fetchMongoDatabase(projectId, databaseId)
  if (!database) {
    throw new Error('Database not found')
  }
  return mapDedicatedDatabaseCredentials(database)
}

export function mongoDatabaseCredentialsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return queryOptions({
    queryKey: ['mongo-database-credentials', 'project', projectId, databaseId],
    queryFn: () => fetchMongoDatabaseCredentials(projectId!, databaseId!),
    enabled: !!projectId && !!databaseId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    gcTime: projectId && databaseId ? 5 * 60 * 1000 : 0,
  })
}

export function useMongoDatabaseCredentials(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useQuery(mongoDatabaseCredentialsQueryOptions(projectId, databaseId))
}

// --------------------------------------------------------------- mutations --

export type UpdateMongoDatabaseInput = {
  databaseId: string
  name?: string
  status?: string
  specification?: string
  replicas?: number
  syncMode?: string
  networkIdleTimeoutSeconds?: number
  networkIPAllowlist?: string[]
  idleTimeoutMinutes?: number
  pitr?: boolean
  pitrRetentionDays?: number
  storageAutoscaling?: boolean
  storageAutoscalingThresholdPercent?: number
  storageAutoscalingMaxGb?: number
}

export async function updateMongoDatabase(
  projectId: string,
  input: UpdateMongoDatabaseInput,
) {
  const { databaseId, ...params } = input
  return sdk.forProject(projectId).mongo.update({ databaseId, ...params })
}

export async function updateMongoDatabaseMaintenance(
  projectId: string,
  databaseId: string,
  day: string,
  hourUtc: number,
) {
  return sdk
    .forProject(projectId)
    .mongo.updateMaintenance({ databaseId, day, hourUtc })
}

export async function createMongoDatabaseUpgrade(
  projectId: string,
  databaseId: string,
  targetVersion: string,
) {
  return sdk
    .forProject(projectId)
    .mongo.createUpgrade({ databaseId, targetVersion })
}

export async function deleteMongoDatabase(
  projectId: string,
  databaseId: string,
) {
  return sdk.forProject(projectId).mongo.delete({ databaseId })
}

export async function resetMongoDatabaseCredentials(
  projectId: string,
  databaseId: string,
) {
  return resetDedicatedDatabaseCredentials(
    sdk.forProject(projectId).mongo,
    databaseId,
  )
}

export function useUpdateMongoDatabase(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (input: Omit<UpdateMongoDatabaseInput, 'databaseId'>) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return updateMongoDatabase(projectId!, {
        databaseId: databaseId!,
        ...input,
      })
    },
    onSuccess: async (database, variables) => {
      if (!projectId || !databaseId) return
      queryClient.setQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        database,
      )
      // Keep the switcher and the databases index in step.
      await refetchProjectDatabaseLists(queryClient, projectId)
      if ('pitr' in variables || 'pitrRetentionDays' in variables) {
        syncDedicatedDatabasePitrCachesAfterUpdate(
          queryClient,
          projectId,
          databaseId,
          database,
        )
      }
    },
  })
}

export function useCreateMongoDatabaseUpgrade(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (targetVersion: string) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return createMongoDatabaseUpgrade(projectId!, databaseId!, targetVersion)
    },
    onSuccess: async (database) => {
      if (!projectId || !databaseId) return
      // The response carries `upgrading`, so the status banner shows at once;
      // realtime moves it back to `ready` when the cutover finishes.
      queryClient.setQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        database,
      )
      await refetchProjectDatabaseLists(queryClient, projectId)
    },
  })
}

export function useUpdateMongoDatabaseMaintenance(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ day, hourUtc }: { day: string; hourUtc: number }) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return updateMongoDatabaseMaintenance(
        projectId!,
        databaseId!,
        day,
        hourUtc,
      )
    },
    onSuccess: async (database) => {
      if (!projectId || !databaseId) return
      queryClient.setQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        database,
      )
    },
  })
}

export function useResetMongoDatabaseCredentials(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      return resetMongoDatabaseCredentials(projectId!, databaseId!)
    },
    onSuccess: async (database) => {
      if (!projectId || !databaseId) return
      queryClient.setQueryData(
        mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
        database,
      )
      queryClient.setQueryData(
        mongoDatabaseCredentialsQueryOptions(projectId, databaseId).queryKey,
        mapDedicatedDatabaseCredentials(database),
      )
      await queryClient.invalidateQueries({
        queryKey: ['dedicated-databases', 'project', projectId],
      })
    },
  })
}

export function useDeleteMongoDatabase(projectId: string | null | undefined) {
  const queryClient = useQueryClient()
  return useMutation({
    // Delete stays available when the database is failed or locked, so
    // people can clean up databases that never became ready.
    mutationFn: (databaseId: string) =>
      deleteMongoDatabase(projectId!, databaseId),
    onSuccess: async (_data, databaseId) => {
      if (!projectId) return
      invalidateDatabaseModel(projectId, databaseId)
      queryClient.removeQueries({
        queryKey: mongoDatabaseQueryOptions(projectId, databaseId).queryKey,
      })
      await refetchProjectDatabaseLists(queryClient, projectId)
    },
  })
}
