/**
 * React Query hooks for the data inside a dedicated MongoDB database:
 * collections, documents, indexes, validation, schema samples, the profiler
 * and running operations. Every call is one database command sent through
 * `executeMongoCommand`.
 */

import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
  type QueryClient,
} from '@tanstack/react-query'
import { requireOperationalDatabase } from '@/lib/databases/dedicated-database-write-lock'
import {
  aggregateCommand,
  collModCommand,
  collectionStatsCommand,
  countCommand,
  createCollectionCommand,
  createIndexesCommand,
  currentOpCommand,
  databaseStorageCommand,
  deleteCommand,
  dropCollectionCommand,
  dropIndexCommand,
  explainCommand,
  findCommand,
  hideIndexCommand,
  insertCommand,
  isKillOpUnauthorized,
  killOpCommand,
  listCollectionsCommand,
  listIndexesCommand,
  MONGO_WRITE_STAGES,
  parseCollections,
  parseCollectionStats,
  parseCurrentOps,
  isMongoExecutionCommand,
  isSystemCollection,
  MONGO_OPERATIONS_AVAILABLE,
  MONGO_STORAGE_BATCH,
  parseDatabaseStats,
  parseIndexes,
  parseProfilerEntries,
  parseProfilerStatus,
  parseWriteResult,
  profilerEntriesCommand,
  profilerStatusCommand,
  renameCollectionCommand,
  sampleCommand,
  stageOperator,
  updateCommand,
  updateIndexTtlCommand,
  updateProfilerCommand,
  updateValidationCommand,
  validateCollectionCommand,
  isValidateBeforeCheckpoint,
  type CreateCollectionInput,
  type CreateIndexInput,
  type MongoCollectionInfo,
  type MongoCommand,
  type MongoFindQuery,
  type MongoIndex,
  type MongoProfilerLevel,
  type MongoUpdateStatement,
  type MongoWriteResult,
} from '@/lib/mongo/commands'
import { suggestIndexes } from '@/lib/mongo/advisor'
import { analyzeSchema } from '@/lib/mongo/schema'
import { summarizeExplain } from '@/lib/mongo/explain'
import { isWriteCommand } from '@/lib/mongo/shell'
import {
  numberValue,
  serializeCommand,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { translate } from '@/lib/i18n/translate'
import { DEFAULT_STALE_TIME } from './constants'
import {
  executeMongoCommand,
  fetchMongoDatabase,
  mongoDatabaseName,
  runMongoCommand,
  runMongoCursor,
} from './mongo-databases'

type Scope = {
  projectId: string | null | undefined
  databaseId: string | null | undefined
}

function dataKey(scope: Scope, ...rest: unknown[]) {
  return [
    'mongo-data',
    'project',
    scope.projectId,
    scope.databaseId,
    ...rest,
  ] as const
}

const baseOptions = {
  staleTime: DEFAULT_STALE_TIME,
  retry: false,
  refetchOnMount: false,
  refetchOnWindowFocus: false,
  refetchOnReconnect: false,
} as const

function enabled(scope: Scope, ...more: unknown[]): boolean {
  return !!scope.projectId && !!scope.databaseId && more.every(Boolean)
}

/** Refresh everything read from one collection after a write. */
export async function invalidateMongoCollection(
  queryClient: QueryClient,
  scope: Scope,
  collection: string,
): Promise<void> {
  await Promise.all(
    ['documents', 'count', 'stats', 'schema', 'aggregation'].map((kind) =>
      queryClient.invalidateQueries({
        queryKey: dataKey(scope, kind, collection),
      }),
    ),
  )
  await queryClient.invalidateQueries({
    queryKey: dataKey(scope, 'database-stats'),
  })
}

async function invalidateCollections(
  queryClient: QueryClient,
  scope: Scope,
): Promise<void> {
  await queryClient.invalidateQueries({
    queryKey: dataKey(scope, 'collections'),
  })
  await queryClient.invalidateQueries({
    queryKey: dataKey(scope, 'database-stats'),
  })
}

/** Throw the first write error; `insert`/`update`/`delete` reply ok with them. */
function throwOnWriteErrors(result: MongoWriteResult): MongoWriteResult {
  const first = result.writeErrors[0]
  if (first) throw new Error(first.message)
  return result
}

async function runWrite(
  scope: Scope,
  command: MongoCommand,
): Promise<MongoWriteResult> {
  const reply = await runMongoCommand(
    scope.projectId!,
    scope.databaseId!,
    command,
  )
  return throwOnWriteErrors(parseWriteResult(reply))
}

// ------------------------------------------------------------- collections --

export function mongoCollectionsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'collections'),
    queryFn: async () =>
      parseCollections(
        await runMongoCursor(projectId!, databaseId!, listCollectionsCommand()),
      ),
    enabled: enabled(scope),
    ...baseOptions,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoCollections(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useQuery(mongoCollectionsQueryOptions(projectId, databaseId))
}

/** The collection's catalog entry (type, options, validator). */
export function useMongoCollection(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
): { collection: MongoCollectionInfo | null; isLoading: boolean } {
  const query = useMongoCollections(projectId, databaseId)
  return {
    collection: query.data?.find((item) => item.name === collection) ?? null,
    isLoading: query.isLoading,
  }
}

export function mongoCollectionStatsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  type: MongoCollectionInfo['type'] | null | undefined,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'stats', collection),
    queryFn: async () => {
      // Views have no storage of their own.
      if (type === 'view') return null
      return parseCollectionStats(
        await runMongoCursor(
          projectId!,
          databaseId!,
          collectionStatsCommand(collection!),
        ),
      )
    },
    enabled: enabled(scope, collection, type),
    ...baseOptions,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoCollectionStats(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  type: MongoCollectionInfo['type'] | null | undefined,
) {
  return useQuery(
    mongoCollectionStatsQueryOptions(projectId, databaseId, collection, type),
  )
}

export function mongoDatabaseStatsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'database-stats'),
    queryFn: async () => {
      const [listing, database] = await Promise.all([
        runMongoCursor(projectId!, databaseId!, listCollectionsCommand()),
        fetchMongoDatabase(projectId!, databaseId!),
      ])
      const collections = parseCollections(listing)
      const stored = collections.filter(
        (item) => item.type !== 'view' && !isSystemCollection(item.name),
      )
      // A time series collection is a view on its buckets, so inside a
      // `$unionWith` its `$collStats` is no longer the first stage: each one
      // is read on its own.
      const batches = stored
        .filter((item) => item.type === 'timeseries')
        .map((item) => [item.name])
      const names = stored
        .filter((item) => item.type !== 'timeseries')
        .map((item) => item.name)
      for (let start = 0; start < names.length; start += MONGO_STORAGE_BATCH) {
        batches.push(names.slice(start, start + MONGO_STORAGE_BATCH))
      }
      const rows: EJsonObject[] = []
      for (const batch of batches) {
        rows.push(
          ...(await runMongoCursor(
            projectId!,
            databaseId!,
            databaseStorageCommand(batch),
          )),
        )
      }
      return parseDatabaseStats(mongoDatabaseName(database), collections, rows)
    },
    enabled: enabled(scope),
    ...baseOptions,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoDatabaseStats(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useQuery(mongoDatabaseStatsQueryOptions(projectId, databaseId))
}

export function useCreateMongoCollection(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (input: CreateCollectionInput) =>
      runMongoCommand(projectId!, databaseId!, createCollectionCommand(input)),
    onSuccess: () => invalidateCollections(queryClient, scope),
  })
}

export function useDropMongoCollection(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (name: string) =>
      runMongoCommand(projectId!, databaseId!, dropCollectionCommand(name)),
    onSuccess: async (_reply, name) => {
      await invalidateCollections(queryClient, scope)
      queryClient.removeQueries({ queryKey: dataKey(scope, 'documents', name) })
    },
  })
}

export function useRenameMongoCollection(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  databaseName: string,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: ({ from, to }: { from: string; to: string }) =>
      runMongoCommand(
        projectId!,
        databaseId!,
        renameCollectionCommand(databaseName, from, to),
      ),
    onSuccess: () => invalidateCollections(queryClient, scope),
  })
}

/** Change a collection's options with `collMod` (TTL, capped size, view pipeline, …). */
export function useUpdateMongoCollection(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: ({
      collection,
      changes,
    }: {
      collection: string
      changes: MongoCommand
    }) =>
      runMongoCommand(
        projectId!,
        databaseId!,
        collModCommand(collection, changes),
      ),
    onSuccess: async (_reply, { collection }) => {
      await invalidateCollections(queryClient, scope)
      await invalidateMongoCollection(queryClient, scope, collection)
    },
  })
}

export function useValidateMongoCollection(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useMutation({
    mutationFn: ({
      collection,
      full,
    }: {
      collection: string
      full?: boolean
    }) =>
      runMongoCommand(
        projectId!,
        databaseId!,
        validateCollectionCommand(collection, full),
      ).catch((error: unknown) => {
        // A collection created since the last checkpoint is checked in the
        // foreground instead.
        if (full || !isValidateBeforeCheckpoint(error)) throw error
        return runMongoCommand(
          projectId!,
          databaseId!,
          validateCollectionCommand(collection, false, false),
        )
      }),
  })
}

// --------------------------------------------------------------- documents --

export type MongoDocumentsPage = {
  documents: EJsonObject[]
  durationMs: number
  truncated: boolean
}

export function mongoDocumentsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  query: MongoFindQuery,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(
      scope,
      'documents',
      collection,
      serializeCommand(query as unknown as MongoCommand),
    ),
    queryFn: async (): Promise<MongoDocumentsPage> => {
      const execution = await executeMongoCommand(
        projectId!,
        databaseId!,
        findCommand(collection!, query),
      )
      return {
        documents: execution.rows,
        durationMs: execution.durationMs,
        truncated: execution.truncated,
      }
    },
    enabled: enabled(scope, collection),
    ...baseOptions,
    placeholderData: keepPreviousData,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoDocuments(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  query: MongoFindQuery,
) {
  return useQuery(
    mongoDocumentsQueryOptions(projectId, databaseId, collection, query),
  )
}

export type MongoCount = { count: number | null; estimated: boolean }

export function mongoDocumentsCountQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  filter: EJsonObject,
  options: { collation?: EJsonObject; hint?: EJsonObject | string } = {},
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(
      scope,
      'count',
      collection,
      serializeCommand({ filter, ...options }),
    ),
    queryFn: async (): Promise<MongoCount> => {
      const filtered = Object.keys(filter).length > 0
      try {
        const reply = await runMongoCommand(
          projectId!,
          databaseId!,
          countCommand(collection!, filter, options),
        )
        return { count: numberValue(reply.n), estimated: !filtered }
      } catch {
        // A filtered count past its time limit leaves the total unknown.
        return { count: null, estimated: false }
      }
    },
    enabled: enabled(scope, collection),
    ...baseOptions,
    placeholderData: keepPreviousData,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoDocumentsCount(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  filter: EJsonObject,
  options: { collation?: EJsonObject; hint?: EJsonObject | string } = {},
) {
  return useQuery(
    mongoDocumentsCountQueryOptions(
      projectId,
      databaseId,
      collection,
      filter,
      options,
    ),
  )
}

export function useInsertMongoDocuments(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (documents: EJsonObject[]) =>
      runWrite(scope, insertCommand(collection, documents)),
    onSuccess: () => invalidateMongoCollection(queryClient, scope, collection),
  })
}

/** Replace the document whose `_id` is `id` (the `_id` it was read with). */
export function useReplaceMongoDocument(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: async ({
      id,
      document,
    }: {
      id: EJson
      document: EJsonObject
    }) => {
      const result = await runWrite(
        scope,
        updateCommand(collection, [{ q: { _id: id }, u: document }]),
      )
      if (result.n === 0) {
        throw new Error('The document no longer exists. Refresh and try again.')
      }
      return result
    },
    onSuccess: () => invalidateMongoCollection(queryClient, scope, collection),
  })
}

export function useDeleteMongoDocuments(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (ids: EJson[]) =>
      runWrite(
        scope,
        deleteCommand(
          collection,
          ids.map((id) => ({ q: { _id: id }, limit: 1 as const })),
        ),
      ),
    onSuccess: () => invalidateMongoCollection(queryClient, scope, collection),
  })
}

/** `updateMany` / `deleteMany` for the documents a filter matches. */
export function useBulkWriteMongoDocuments(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (
      input:
        | {
            kind: 'update'
            filter: EJsonObject
            update: MongoUpdateStatement['u']
            upsert?: boolean
          }
        | { kind: 'delete'; filter: EJsonObject },
    ) =>
      input.kind === 'update'
        ? runWrite(
            scope,
            updateCommand(collection, [
              {
                q: input.filter,
                u: input.update,
                multi: true,
                upsert: input.upsert,
              },
            ]),
          )
        : runWrite(
            scope,
            deleteCommand(collection, [{ q: input.filter, limit: 0 }]),
          ),
    onSuccess: () => invalidateMongoCollection(queryClient, scope, collection),
  })
}

// ----------------------------------------------------------------- explain --

export function useExplainMongoCommand(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useMutation({
    mutationFn: async ({ command }: { command: MongoCommand }) => {
      const reply = await runMongoCommand(
        projectId!,
        databaseId!,
        explainCommand(command),
      )
      return { raw: reply, summary: summarizeExplain(reply) }
    },
  })
}

// ------------------------------------------------------------ aggregations --

/** Stages that may run in a preview: everything up to a write stage. */
export function previewablePipeline(pipeline: EJson[]): EJson[] {
  const end = pipeline.findIndex((stage) =>
    (MONGO_WRITE_STAGES as readonly string[]).includes(
      stageOperator(stage) ?? '',
    ),
  )
  return end === -1 ? pipeline : pipeline.slice(0, end)
}

export function mongoAggregationPreviewQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  pipeline: EJson[] | null,
  limit: number,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(
      scope,
      'aggregation',
      collection,
      serializeCommand({ pipeline, limit }),
    ),
    queryFn: async () => {
      const execution = await executeMongoCommand(
        projectId!,
        databaseId!,
        aggregateCommand(
          collection!,
          [...previewablePipeline(pipeline ?? []), { $limit: limit }],
          {
            batchSize: limit,
          },
        ),
      )
      return { documents: execution.rows, durationMs: execution.durationMs }
    },
    enabled: enabled(scope, collection, pipeline),
    ...baseOptions,
    placeholderData: keepPreviousData,
    gcTime: 60 * 1000,
  })
}

export function useMongoAggregationPreview(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  pipeline: EJson[] | null,
  limit: number,
) {
  return useQuery(
    mongoAggregationPreviewQueryOptions(
      projectId,
      databaseId,
      collection,
      pipeline,
      limit,
    ),
  )
}

/** Run a whole pipeline, write stages included, when someone asks for it. */
export function useRunMongoAggregation(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: async ({
      pipeline,
      limit,
    }: {
      pipeline: EJson[]
      limit: number
    }) => {
      const writes = pipeline.some((stage) =>
        (MONGO_WRITE_STAGES as readonly string[]).includes(
          stageOperator(stage) ?? '',
        ),
      )
      const execution = await executeMongoCommand(
        projectId!,
        databaseId!,
        aggregateCommand(collection, pipeline, {
          batchSize: limit,
          allowDiskUse: true,
        }),
      )
      return {
        documents: execution.rows,
        durationMs: execution.durationMs,
        writes,
      }
    },
    onSuccess: async ({ writes }) => {
      if (writes) await invalidateCollections(queryClient, scope)
    },
  })
}

// ---------------------------------------------------------------- indexes --

export function mongoIndexesQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'indexes', collection),
    queryFn: async () =>
      parseIndexes(
        await runMongoCursor(
          projectId!,
          databaseId!,
          listIndexesCommand(collection!),
        ),
      ),
    enabled: enabled(scope, collection),
    ...baseOptions,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoIndexes(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
) {
  return useQuery(mongoIndexesQueryOptions(projectId, databaseId, collection))
}

function useIndexMutation<TInput>(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  build: (input: TInput) => { collection: string; command: MongoCommand },
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (input: TInput) => {
      const { command } = build(input)
      return runMongoCommand(projectId!, databaseId!, command)
    },
    onSuccess: async (_reply, input) => {
      const { collection } = build(input)
      await queryClient.invalidateQueries({
        queryKey: dataKey(scope, 'indexes', collection),
      })
      await queryClient.invalidateQueries({
        queryKey: dataKey(scope, 'stats', collection),
      })
      await queryClient.invalidateQueries({
        queryKey: dataKey(scope, 'advisor'),
      })
    },
  })
}

export function useCreateMongoIndex(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useIndexMutation(
    projectId,
    databaseId,
    (input: { collection: string; index: CreateIndexInput }) => ({
      collection: input.collection,
      command: createIndexesCommand(input.collection, input.index),
    }),
  )
}

export function useDropMongoIndex(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useIndexMutation(
    projectId,
    databaseId,
    (input: { collection: string; name: string }) => ({
      collection: input.collection,
      command: dropIndexCommand(input.collection, input.name),
    }),
  )
}

export function useHideMongoIndex(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useIndexMutation(
    projectId,
    databaseId,
    (input: { collection: string; name: string; hidden: boolean }) => ({
      collection: input.collection,
      command: hideIndexCommand(input.collection, input.name, input.hidden),
    }),
  )
}

export function useUpdateMongoIndexTtl(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useIndexMutation(
    projectId,
    databaseId,
    (input: {
      collection: string
      name: string
      expireAfterSeconds: number
    }) => ({
      collection: input.collection,
      command: updateIndexTtlCommand(
        input.collection,
        input.name,
        input.expireAfterSeconds,
      ),
    }),
  )
}

// ------------------------------------------------------------- validation --

export function useUpdateMongoValidation(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (input: {
      collection: string
      validator: EJsonObject
      level: string
      action: string
    }) =>
      runMongoCommand(
        projectId!,
        databaseId!,
        updateValidationCommand(input.collection, input),
      ),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: dataKey(scope, 'collections'),
      }),
  })
}

// ------------------------------------------------------------------ schema --

export function mongoSchemaQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  size: number,
  filter: EJsonObject,
  run: number,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(
      scope,
      'schema',
      collection,
      size,
      serializeCommand(filter),
      run,
    ),
    queryFn: async () => {
      const documents = await runMongoCursor(
        projectId!,
        databaseId!,
        sampleCommand(collection!, size, filter),
      )
      return analyzeSchema(documents)
    },
    enabled: enabled(scope, collection),
    ...baseOptions,
    placeholderData: keepPreviousData,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoSchema(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  collection: string | null | undefined,
  size: number,
  filter: EJsonObject,
  run: number,
) {
  return useQuery(
    mongoSchemaQueryOptions(
      projectId,
      databaseId,
      collection,
      size,
      filter,
      run,
    ),
  )
}

// ------------------------------------------------------------- operations --

export function mongoCurrentOpsQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  options: { idle: boolean; refetchInterval: number | false },
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'current-ops', options.idle),
    queryFn: async () =>
      parseCurrentOps(
        await runMongoCursor(
          projectId!,
          databaseId!,
          currentOpCommand({ idle: options.idle }),
        ),
      ),
    enabled: enabled(scope) && MONGO_OPERATIONS_AVAILABLE,
    ...baseOptions,
    staleTime: 0,
    refetchInterval: options.refetchInterval,
    placeholderData: keepPreviousData,
    gcTime: 60 * 1000,
  })
}

export function useMongoCurrentOps(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  options: { idle: boolean; refetchInterval: number | false },
) {
  return useQuery(mongoCurrentOpsQueryOptions(projectId, databaseId, options))
}

export function useKillMongoOp(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  const refreshOps = () =>
    queryClient.invalidateQueries({ queryKey: dataKey(scope, 'current-ops') })
  return useMutation({
    mutationFn: async (opid: EJson) => {
      requireOperationalDatabase(queryClient, projectId!, databaseId!)
      try {
        return await runMongoCommand(
          projectId!,
          databaseId!,
          killOpCommand(opid),
        )
      } catch (error) {
        // Without the killop privilege, MongoDB answers a kill of an
        // operation that has already ended (an unknown opid) as unauthorized.
        if (!isKillOpUnauthorized(error)) throw error
        await refreshOps()
        throw new Error(translate('The operation already finished.'), {
          cause: error,
        })
      }
    },
    onSuccess: () => refreshOps(),
  })
}

// --------------------------------------------------------------- profiler --

export function mongoProfilerStatusQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'profiler-status'),
    queryFn: async () =>
      parseProfilerStatus(
        await runMongoCommand(projectId!, databaseId!, profilerStatusCommand()),
      ),
    enabled: enabled(scope) && isMongoExecutionCommand('profile'),
    ...baseOptions,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoProfilerStatus(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  return useQuery(mongoProfilerStatusQueryOptions(projectId, databaseId))
}

export function useUpdateMongoProfiler(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: (status: {
      level: MongoProfilerLevel
      slowms: number
      sampleRate: number
    }) =>
      runMongoCommand(projectId!, databaseId!, updateProfilerCommand(status)),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: dataKey(scope, 'profiler-status'),
      }),
  })
}

export function mongoProfilerEntriesQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  databaseName: string,
  options: { limit: number; collection?: string; minMillis?: number },
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(
      scope,
      'profiler',
      options.limit,
      options.collection ?? '',
      options.minMillis ?? 0,
    ),
    queryFn: async () =>
      parseProfilerEntries(
        await runMongoCursor(
          projectId!,
          databaseId!,
          profilerEntriesCommand({ ...options, databaseName }),
        ),
      ),
    enabled: enabled(scope, databaseName),
    ...baseOptions,
    placeholderData: keepPreviousData,
    gcTime: 60 * 1000,
  })
}

export function useMongoProfilerEntries(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  databaseName: string,
  options: { limit: number; collection?: string; minMillis?: number },
) {
  return useQuery(
    mongoProfilerEntriesQueryOptions(
      projectId,
      databaseId,
      databaseName,
      options,
    ),
  )
}

/** Index suggestions from the latest profiler entries. */
export function mongoAdvisorQueryOptions(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  databaseName: string,
) {
  const scope = { projectId, databaseId }
  return queryOptions({
    queryKey: dataKey(scope, 'advisor'),
    queryFn: async () => {
      const entries = parseProfilerEntries(
        await runMongoCursor(
          projectId!,
          databaseId!,
          profilerEntriesCommand({ limit: 500, databaseName }),
        ),
      )
      const collections = Array.from(
        new Set(entries.map((entry) => entry.collection).filter(Boolean)),
      ).filter(
        (name) => !name.startsWith('system.') && !name.startsWith('$cmd'),
      )
      const indexes: Record<string, MongoIndex[]> = {}
      await Promise.all(
        collections.map(async (name) => {
          try {
            indexes[name] = parseIndexes(
              await runMongoCursor(
                projectId!,
                databaseId!,
                listIndexesCommand(name),
              ),
            )
          } catch {
            indexes[name] = []
          }
        }),
      )
      return {
        suggestions: suggestIndexes(entries, indexes),
        analyzed: entries.length,
      }
    },
    enabled: enabled(scope, databaseName),
    ...baseOptions,
    gcTime: 5 * 60 * 1000,
  })
}

export function useMongoAdvisor(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
  databaseName: string,
) {
  return useQuery(mongoAdvisorQueryOptions(projectId, databaseId, databaseName))
}

// ------------------------------------------------------------------- shell --

/** Run any command typed in the shell. */
export function useRunMongoShellCommand(
  projectId: string | null | undefined,
  databaseId: string | null | undefined,
) {
  const queryClient = useQueryClient()
  const scope = { projectId, databaseId }
  return useMutation({
    mutationFn: ({
      command,
      timeoutSeconds,
    }: {
      command: MongoCommand
      timeoutSeconds?: number
    }) => executeMongoCommand(projectId!, databaseId!, command, timeoutSeconds),
    onSuccess: async (_execution, { command }) => {
      // A write from the shell can change any collection, its indexes or the
      // collection list, so every view of this database refreshes.
      if (isWriteCommand(command))
        await queryClient.invalidateQueries({ queryKey: dataKey(scope) })
    },
  })
}
