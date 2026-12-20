/**
 * Monitor and Connections data for dedicated MongoDB databases: running
 * operations and connections, database and server stats, and the storage
 * and activity of each collection. Every read is one database command sent
 * through `executeMongoCommand`; `@/lib/mongo/metrics` reads the replies.
 */
import { useCallback } from 'react'
import { queryOptions, useQuery } from '@tanstack/react-query'
import {
  collectionStatsCommand,
  helloCommand,
  isMongoExecutionCommand,
  listCollectionsCommand,
  MONGO_OPERATIONS_AVAILABLE,
  parseCollections,
  parseCollectionStats,
  type MongoCurrentOp,
} from '@/lib/mongo/commands'
import {
  parseMongoServer,
  type MongoCollectionActivity,
  type MongoDatabaseActivity,
} from '@/lib/mongo/metrics'
import { DEFAULT_STALE_TIME } from './constants'
import {
  mongoCurrentOpsQueryOptions,
  mongoDatabaseStatsQueryOptions,
} from './mongo-collections'
import { runMongoCommand, runMongoCursor } from './mongo-databases'

/** The Monitor's KPIs, connection states and health refresh this often. */
const METRICS_POLL_INTERVAL_MS = 60_000
/** The Connections list refreshes this often. */
export const MONGO_CONNECTIONS_POLL_INTERVAL_MS = 30_000

/** `$collStats` runs once per collection, this many at a time... */
const COLLECTION_STATS_CONCURRENCY = 4
/** ...for at most this many collections. */
export const MONGO_COLLECTION_ACTIVITY_LIMIT = 100

const NO_OPERATIONS: MongoCurrentOp[] = []

function metricsKey(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  ...rest: unknown[]
) {
  return ['mongo-data', 'project', projectId, databaseId, ...rest] as const
}

const baseOptions = {
  staleTime: DEFAULT_STALE_TIME,
  retry: false,
  refetchOnMount: false,
  refetchOnWindowFocus: false,
  refetchOnReconnect: false,
  gcTime: 5 * 60 * 1000,
} as const

// ------------------------------------------------------------------ server --

export function mongoServerQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return queryOptions({
    queryKey: metricsKey(projectId, databaseId, 'server'),
    queryFn: async () =>
      parseMongoServer(
        await runMongoCommand(projectId!, databaseId!, helloCommand()),
      ),
    enabled: !!projectId && !!databaseId,
    ...baseOptions,
  })
}

// ------------------------------------------------------------- collections --

/**
 * Storage and activity of each collection. `$collStats` has to be the first
 * stage of its own pipeline, so this is one command per collection. Views
 * have no storage of their own and are left out.
 */
export async function fetchMongoCollectionActivity(
  projectId: string,
  databaseId: string,
): Promise<MongoDatabaseActivity> {
  const collections = parseCollections(
    await runMongoCursor(projectId, databaseId, listCollectionsCommand()),
  ).filter((collection) => collection.type !== 'view')
  const read = collections.slice(0, MONGO_COLLECTION_ACTIVITY_LIMIT)
  const activity: (MongoCollectionActivity | null)[] = read.map(() => null)
  let firstError: unknown = null
  let next = 0

  const work = async () => {
    while (next < read.length) {
      const index = next++
      const { name, type } = read[index]
      try {
        const rows = await runMongoCursor(
          projectId,
          databaseId,
          collectionStatsCommand(name),
        )
        activity[index] = { name, type, stats: parseCollectionStats(rows) }
      } catch (error) {
        // A collection dropped since the listing; the rest still count.
        firstError ??= error
      }
    }
  }
  await Promise.all(
    Array.from(
      { length: Math.min(COLLECTION_STATS_CONCURRENCY, read.length) },
      work,
    ),
  )

  const rows = activity.filter(
    (row): row is MongoCollectionActivity => row !== null,
  )
  if (rows.length === 0 && firstError) throw firstError
  return { collections: rows, truncated: collections.length > read.length }
}

export function mongoCollectionActivityQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return queryOptions({
    queryKey: metricsKey(projectId, databaseId, 'collection-activity'),
    queryFn: () => fetchMongoCollectionActivity(projectId!, databaseId!),
    enabled: !!projectId && !!databaseId,
    ...baseOptions,
  })
}

export function useMongoCollectionActivity(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const query = useQuery(
    mongoCollectionActivityQueryOptions(projectId, databaseId),
  )
  return {
    activity: query.data ?? null,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    error: query.error,
    refetch: query.refetch,
  }
}

// ---------------------------------------------------------------- sampling --

/**
 * Polls running operations, the database's storage and the server's start
 * while the Monitor is open: its overview KPIs, connection states and
 * health. Operations and the server's start are read only where the API runs
 * `$currentOp` and `hello`.
 */
export function useMongoMetricsSampling(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  options?: { enabled?: boolean; pollIntervalMs?: number },
) {
  const enabled = (options?.enabled ?? true) && !!projectId && !!databaseId
  const refetchInterval = enabled
    ? (options?.pollIntervalMs ?? METRICS_POLL_INTERVAL_MS)
    : false

  const operations = useQuery({
    ...mongoCurrentOpsQueryOptions(projectId, databaseId, {
      idle: true,
      refetchInterval,
    }),
    enabled: enabled && MONGO_OPERATIONS_AVAILABLE,
  })
  const databaseStats = useQuery({
    ...mongoDatabaseStatsQueryOptions(projectId, databaseId),
    enabled,
    refetchInterval,
  })
  const server = useQuery({
    ...mongoServerQueryOptions(projectId, databaseId),
    enabled: enabled && isMongoExecutionCommand('hello'),
    refetchInterval,
  })

  const { refetch: refetchOperations } = operations
  const { refetch: refetchDatabaseStats } = databaseStats
  const { refetch: refetchServer } = server
  const refresh = useCallback(
    () =>
      Promise.all([
        refetchOperations(),
        refetchDatabaseStats(),
        refetchServer(),
      ]),
    [refetchOperations, refetchDatabaseStats, refetchServer],
  )

  return {
    operations: operations.data ?? NO_OPERATIONS,
    databaseStats: databaseStats.data ?? null,
    server: server.data ?? null,
    lastRecordedAt:
      operations.dataUpdatedAt > 0 ? operations.dataUpdatedAt : null,
    isLoading: operations.isLoading,
    isDatabaseStatsLoading: databaseStats.isLoading,
    isFetching:
      operations.isFetching || databaseStats.isFetching || server.isFetching,
    error: operations.error ?? databaseStats.error ?? server.error ?? null,
    refresh,
  }
}

// ------------------------------------------------------------- connections --

/** Every connection of the app user, idle ones included, for the list. */
export function mongoConnectionsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return {
    ...mongoCurrentOpsQueryOptions(projectId, databaseId, {
      idle: true,
      refetchInterval: MONGO_CONNECTIONS_POLL_INTERVAL_MS,
    }),
    refetchOnWindowFocus: true,
    refetchOnReconnect: true,
  }
}

export function useMongoConnections(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const query = useQuery(mongoConnectionsQueryOptions(projectId, databaseId))
  return {
    operations: query.data ?? NO_OPERATIONS,
    lastRecordedAt: query.dataUpdatedAt > 0 ? query.dataUpdatedAt : null,
    isLoading: query.isLoading,
    isFetching: query.isFetching,
    error: query.error,
    refetch: query.refetch,
  }
}
