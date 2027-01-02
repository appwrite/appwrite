/**
 * Database commands the Console sends through the Mongo execution API, and
 * readers for their replies.
 *
 * Each builder returns a plain command document; `toCanonical` (in
 * `./ejson`) types its numbers before it is sent. Every command runs against
 * the customer database: the API refuses a top-level `$db`, and its sidecar
 * runs only the commands in `MONGO_EXECUTION_COMMANDS`.
 */
import {
  bsonType,
  double,
  isEJsonObject,
  numberValue,
  type EJson,
  type EJsonObject,
} from './ejson'
import { translate } from '@/lib/i18n/translate'

export type MongoCommand = Record<string, unknown>

export const MONGO_ADMIN_DATABASE = 'admin'

/**
 * The commands the execution API runs, whoever calls it. Its sidecar refuses
 * every other command, and also `$where`, `$function`, `$accumulator` and the
 * `$currentOp`, `$listSessions`, `$listLocalSessions` and `$changeStream`
 * stages. Diagnostics that need another command (`explain`, `dbStats`,
 * `validate`, `renameCollection`, `$currentOp`, `profile`) are not available
 * from the Console.
 */
export const MONGO_EXECUTION_COMMANDS = [
  'find',
  'aggregate',
  'count',
  'distinct',
  'insert',
  'update',
  'delete',
  'findAndModify',
  'listCollections',
  'listIndexes',
  'create',
  'createIndexes',
  'collMod',
  'drop',
  'dropIndexes',
  'ping',
] as const

export type MongoExecutionCommand = (typeof MONGO_EXECUTION_COMMANDS)[number]

/** Stages the API refuses anywhere in a pipeline. */
export const MONGO_REFUSED_STAGES = [
  '$currentOp',
  '$listSessions',
  '$listLocalSessions',
  '$changeStream',
] as const

/**
 * Whether the Console can list running operations and connections, and end
 * one: they come from `$currentOp` and `killOp`.
 */
export const MONGO_OPERATIONS_AVAILABLE =
  !(MONGO_REFUSED_STAGES as readonly string[]).includes('$currentOp') &&
  (MONGO_EXECUTION_COMMANDS as readonly string[]).includes('killOp')

/** The first refused stage anywhere in `value`, a pipeline or a document. */
function refusedStage(value: unknown): string | null {
  if (Array.isArray(value)) {
    for (const item of value) {
      const stage = refusedStage(item)
      if (stage) return stage
    }
    return null
  }
  if (typeof value !== 'object' || value === null) return null
  for (const [key, child] of Object.entries(value)) {
    if ((MONGO_REFUSED_STAGES as readonly string[]).includes(key)) return key
    const stage = refusedStage(child)
    if (stage) return stage
  }
  return null
}

export function isMongoExecutionCommand(
  name: string,
): name is MongoExecutionCommand {
  return (MONGO_EXECUTION_COMMANDS as readonly string[]).includes(name)
}

/** A command the execution API would refuse, caught before it is sent. */
export class MongoCommandUnavailableError extends Error {
  readonly command: string

  constructor(command: string, message: string) {
    super(message)
    this.name = 'MongoCommandUnavailableError'
    this.command = command
  }
}

/**
 * Throws for a command the execution API refuses: a name outside
 * `MONGO_EXECUTION_COMMANDS`, or a top-level field starting with `$` (such
 * as `$db`). The API would answer with a 400 or 403; this says why instead.
 */
export function assertMongoExecutionCommand(command: MongoCommand): void {
  const name = Object.keys(command)[0] ?? ''
  if (!isMongoExecutionCommand(name)) {
    throw new MongoCommandUnavailableError(
      name,
      translate(
        "The Console can't run {name}. Connect to the database directly to run it.",
      ).replace('{name}', `\`${name}\``),
    )
  }
  const reserved = Object.keys(command).find((key) => key.startsWith('$'))
  if (reserved) {
    throw new MongoCommandUnavailableError(
      name,
      translate(
        "Commands run against this database only, so {name} can't be set.",
      ).replace('{name}', () => `\`${reserved}\``),
    )
  }
  const stage = refusedStage(command.pipeline)
  if (stage) {
    throw new MongoCommandUnavailableError(
      name,
      translate(
        "The Console can't run the {name} stage. Connect to the database directly to run it.",
      ).replace('{name}', () => `\`${stage}\``),
    )
  }
}

export function isMongoCommandUnavailable(
  error: unknown,
): error is MongoCommandUnavailableError {
  return error instanceof MongoCommandUnavailableError
}

/** Longest a Console read may run on the server before it is cut off. */
export const MONGO_READ_MAX_TIME_MS = 15_000
/** Counts with a filter scan the collection; past this, show an estimate. */
export const MONGO_COUNT_MAX_TIME_MS = 5_000

export const MONGO_DEFAULT_PAGE_SIZE = 20
export const MONGO_PAGE_SIZES = [10, 20, 50, 100] as const

/** `system.*` collections belong to the server (profiler, views, buckets). */
export function isSystemCollection(name: string): boolean {
  return name.startsWith('system.')
}

// ------------------------------------------------------------- collections --

export type MongoCollectionType = 'collection' | 'view' | 'timeseries'

export type MongoCollectionInfo = {
  name: string
  type: MongoCollectionType
  /** Creation options: capped, size, max, validator, timeseries, viewOn, … */
  options: EJsonObject
  readOnly: boolean
  uuid: string | null
}

export function listCollectionsCommand(): MongoCommand {
  return { listCollections: 1, authorizedCollections: true, nameOnly: false }
}

export function parseCollections(rows: EJsonObject[]): MongoCollectionInfo[] {
  return rows
    .map((row): MongoCollectionInfo | null => {
      const name = typeof row.name === 'string' ? row.name : null
      if (!name) return null
      const rawType = typeof row.type === 'string' ? row.type : 'collection'
      const type: MongoCollectionType =
        rawType === 'view' || rawType === 'timeseries' ? rawType : 'collection'
      const info = isEJsonObject(row.info) ? row.info : {}
      const uuid =
        isEJsonObject(info.uuid) && isEJsonObject(info.uuid.$binary)
          ? String(info.uuid.$binary.base64)
          : null
      return {
        name,
        type,
        options: isEJsonObject(row.options) ? row.options : {},
        readOnly: info.readOnly === true || type === 'view',
        uuid,
      }
    })
    .filter((item): item is MongoCollectionInfo => item !== null)
    .filter((item) => !isSystemCollection(item.name))
    .sort((a, b) => a.name.localeCompare(b.name))
}

export type CreateCollectionInput = {
  name: string
  capped?: { size: number; max?: number }
  timeseries?: {
    timeField: string
    metaField?: string
    granularity?: 'seconds' | 'minutes' | 'hours'
  }
  expireAfterSeconds?: number
  clustered?: boolean
  validator?: EJsonObject
  validationLevel?: 'off' | 'strict' | 'moderate'
  validationAction?: 'error' | 'warn'
  collation?: EJsonObject
  view?: { viewOn: string; pipeline: EJson[] }
}

export function createCollectionCommand(
  input: CreateCollectionInput,
): MongoCommand {
  const command: MongoCommand = { create: input.name }
  if (input.view) {
    command.viewOn = input.view.viewOn
    command.pipeline = input.view.pipeline
    if (input.collation) command.collation = input.collation
    return command
  }
  if (input.capped) {
    command.capped = true
    command.size = input.capped.size
    if (input.capped.max) command.max = input.capped.max
  }
  if (input.timeseries) {
    const timeseries: MongoCommand = { timeField: input.timeseries.timeField }
    if (input.timeseries.metaField)
      timeseries.metaField = input.timeseries.metaField
    if (input.timeseries.granularity)
      timeseries.granularity = input.timeseries.granularity
    command.timeseries = timeseries
  }
  if (input.expireAfterSeconds !== undefined) {
    command.expireAfterSeconds = input.expireAfterSeconds
  }
  if (input.clustered) {
    command.clusteredIndex = { key: { _id: 1 }, unique: true }
  }
  if (input.validator) command.validator = input.validator
  if (input.validationLevel) command.validationLevel = input.validationLevel
  if (input.validationAction) command.validationAction = input.validationAction
  if (input.collation) command.collation = input.collation
  return command
}

export function dropCollectionCommand(name: string): MongoCommand {
  return { drop: name }
}

/** Renames inside the customer database; the server takes it on `admin`. */
export function renameCollectionCommand(
  databaseName: string,
  from: string,
  to: string,
  dropTarget = false,
): MongoCommand {
  return {
    renameCollection: `${databaseName}.${from}`,
    to: `${databaseName}.${to}`,
    dropTarget,
    $db: MONGO_ADMIN_DATABASE,
  }
}

export function collModCommand(
  collection: string,
  changes: MongoCommand,
): MongoCommand {
  return { collMod: collection, ...changes }
}

// ---------------------------------------------------------------- documents --

export type MongoFindQuery = {
  filter: EJsonObject
  projection?: EJsonObject
  sort?: EJsonObject
  collation?: EJsonObject
  hint?: EJsonObject | string
  skip?: number
  limit: number
  maxTimeMS?: number
}

export function findCommand(
  collection: string,
  query: MongoFindQuery,
): MongoCommand {
  const command: MongoCommand = {
    find: collection,
    filter: query.filter,
    limit: query.limit,
    // The whole page comes back in the first batch, which ends the cursor.
    // (`singleBatch` would say so outright, but a view turns the find into an
    // aggregation, which rejects it; the API kills any cursor a reply leaves
    // open.)
    batchSize: query.limit,
    maxTimeMS: query.maxTimeMS ?? MONGO_READ_MAX_TIME_MS,
  }
  if (query.projection && Object.keys(query.projection).length) {
    command.projection = query.projection
  }
  if (query.sort && Object.keys(query.sort).length) command.sort = query.sort
  if (query.collation && Object.keys(query.collation).length) {
    command.collation = query.collation
  }
  if (
    query.hint &&
    (typeof query.hint === 'string' || Object.keys(query.hint).length)
  ) {
    command.hint = query.hint
  }
  if (query.skip) command.skip = query.skip
  return command
}

/**
 * A count: from collection metadata when there is no filter (instant, may be
 * approximate after an unclean shutdown), otherwise an exact count bounded by
 * `MONGO_COUNT_MAX_TIME_MS`.
 */
export function countCommand(
  collection: string,
  filter: EJsonObject,
  options: { collation?: EJsonObject; hint?: EJsonObject | string } = {},
): MongoCommand {
  const command: MongoCommand = { count: collection }
  if (Object.keys(filter).length) {
    command.query = filter
    command.maxTimeMS = MONGO_COUNT_MAX_TIME_MS
  }
  if (options.collation && Object.keys(options.collation).length) {
    command.collation = options.collation
  }
  if (
    options.hint &&
    (typeof options.hint === 'string' || Object.keys(options.hint).length)
  ) {
    command.hint = options.hint
  }
  return command
}

export function insertCommand(
  collection: string,
  documents: EJsonObject[],
): MongoCommand {
  return { insert: collection, documents, ordered: true }
}

export type MongoUpdateStatement = {
  q: EJsonObject
  u: EJsonObject | EJson[]
  upsert?: boolean
  multi?: boolean
  collation?: EJsonObject
  arrayFilters?: EJson[]
}

export function updateCommand(
  collection: string,
  updates: MongoUpdateStatement[],
): MongoCommand {
  return {
    update: collection,
    updates: updates.map((statement) => {
      const out: MongoCommand = { q: statement.q, u: statement.u }
      if (statement.upsert) out.upsert = true
      if (statement.multi) out.multi = true
      if (statement.collation) out.collation = statement.collation
      if (statement.arrayFilters?.length)
        out.arrayFilters = statement.arrayFilters
      return out
    }),
    ordered: true,
  }
}

/** Delete every match (`limit: 0`) or the first one (`limit: 1`). */
export function deleteCommand(
  collection: string,
  deletes: { q: EJsonObject; limit: 0 | 1; collation?: EJsonObject }[],
): MongoCommand {
  return {
    delete: collection,
    deletes: deletes.map((statement) => {
      const out: MongoCommand = { q: statement.q, limit: statement.limit }
      if (statement.collation) out.collation = statement.collation
      return out
    }),
    ordered: true,
  }
}

export type MongoWriteResult = {
  n: number
  nModified: number
  upserted: number
  writeErrors: { index: number; code: number; message: string }[]
}

export function parseWriteResult(
  reply: EJsonObject | undefined,
): MongoWriteResult {
  const errors = Array.isArray(reply?.writeErrors) ? reply.writeErrors : []
  return {
    n: numberValue(reply?.n) ?? 0,
    nModified: numberValue(reply?.nModified) ?? 0,
    upserted: Array.isArray(reply?.upserted) ? reply.upserted.length : 0,
    writeErrors: errors.filter(isEJsonObject).map((error) => ({
      index: numberValue(error.index) ?? 0,
      code: numberValue(error.code) ?? 0,
      message: typeof error.errmsg === 'string' ? error.errmsg : 'Write failed',
    })),
  }
}

// ------------------------------------------------------------ aggregations --

export function aggregateCommand(
  collection: string | 1,
  pipeline: EJson[],
  options: {
    batchSize?: number
    maxTimeMS?: number
    allowDiskUse?: boolean
    collation?: EJsonObject
    hint?: EJsonObject | string
    let?: EJsonObject
    comment?: EJson
    bypassDocumentValidation?: boolean
    $db?: string
  } = {},
): MongoCommand {
  const command: MongoCommand = {
    aggregate: collection,
    pipeline,
    cursor: options.batchSize ? { batchSize: options.batchSize } : {},
    maxTimeMS: options.maxTimeMS ?? MONGO_READ_MAX_TIME_MS,
  }
  if (options.allowDiskUse) command.allowDiskUse = true
  if (options.collation && Object.keys(options.collation).length) {
    command.collation = options.collation
  }
  if (
    options.hint &&
    (typeof options.hint === 'string' || Object.keys(options.hint).length)
  ) {
    command.hint = options.hint
  }
  if (options.let && Object.keys(options.let).length) command.let = options.let
  if (options.comment !== undefined) command.comment = options.comment
  if (options.bypassDocumentValidation) command.bypassDocumentValidation = true
  if (options.$db) command.$db = options.$db
  return command
}

/** Stages that write and so never run in a preview. */
export const MONGO_WRITE_STAGES = ['$out', '$merge'] as const

/** The operator of a pipeline stage (`$match`), or null when malformed. */
export function stageOperator(stage: EJson): string | null {
  if (!isEJsonObject(stage)) return null
  const keys = Object.keys(stage)
  return keys.length === 1 && keys[0].startsWith('$') ? keys[0] : null
}

export const MONGO_STAGE_OPERATORS = [
  '$match',
  '$project',
  '$addFields',
  '$set',
  '$unset',
  '$group',
  '$sort',
  '$limit',
  '$skip',
  '$unwind',
  '$lookup',
  '$facet',
  '$bucket',
  '$bucketAuto',
  '$count',
  '$sortByCount',
  '$replaceRoot',
  '$replaceWith',
  '$sample',
  '$geoNear',
  '$graphLookup',
  '$unionWith',
  '$densify',
  '$fill',
  '$setWindowFields',
  '$redact',
  // `$documents` is left out: it runs only in a database aggregation
  // (`aggregate: 1`), and these stages build a collection's pipeline.
  '$out',
  '$merge',
] as const

/**
 * Starting text for a new stage, the way Compass seeds its stage editors.
 * Each one is valid shell syntax, so a new stage can run as it is.
 */
export const MONGO_STAGE_TEMPLATES: Record<string, string> = {
  $match: "{\n  status: 'active'\n}",
  $project: '{\n  field: 1\n}',
  $addFields: "{\n  total: { $sum: '$items.price' }\n}",
  $set: "{\n  total: { $sum: '$items.price' }\n}",
  $unset: "'field'",
  $group: "{\n  _id: '$field',\n  count: { $sum: 1 }\n}",
  $sort: '{\n  field: -1\n}',
  $limit: '10',
  $skip: '10',
  $unwind: "{\n  path: '$arrayField',\n  preserveNullAndEmptyArrays: false\n}",
  $lookup:
    "{\n  from: 'collection',\n  localField: 'field',\n  foreignField: '_id',\n  as: 'joined'\n}",
  $facet: '{\n  outputField: [\n    { $match: {} }\n  ]\n}',
  $bucket:
    "{\n  groupBy: '$field',\n  boundaries: [0, 100, 1000],\n  default: 'other'\n}",
  $bucketAuto: "{\n  groupBy: '$field',\n  buckets: 5\n}",
  $count: "'total'",
  $sortByCount: "'$field'",
  $replaceRoot: "{\n  newRoot: '$field'\n}",
  $replaceWith: "'$field'",
  $sample: '{\n  size: 5\n}',
  $geoNear:
    "{\n  near: { type: 'Point', coordinates: [0, 0] },\n  distanceField: 'distance',\n  spherical: true\n}",
  $graphLookup:
    "{\n  from: 'collection',\n  startWith: '$field',\n  connectFromField: 'field',\n  connectToField: '_id',\n  as: 'graph'\n}",
  $unionWith: "{\n  coll: 'collection',\n  pipeline: []\n}",
  $densify:
    "{\n  field: 'timestamp',\n  range: { step: 1, unit: 'hour', bounds: 'full' }\n}",
  $fill: "{\n  output: { field: { method: 'linear' } }\n}",
  $setWindowFields:
    "{\n  sortBy: { field: 1 },\n  output: {\n    total: { $sum: '$value', window: { documents: ['unbounded', 'current'] } }\n  }\n}",
  $redact: "{\n  $cond: { if: true, then: '$$DESCEND', else: '$$PRUNE' }\n}",
  $out: "'collection'",
  $merge:
    "{\n  into: 'collection',\n  whenMatched: 'merge',\n  whenNotMatched: 'insert'\n}",
}

// ---------------------------------------------------------------- indexes --

export type MongoIndexKeyValue =
  | 1
  | -1
  | 'text'
  | '2dsphere'
  | '2d'
  | 'hashed'
  | string

export type MongoIndex = {
  name: string
  key: { field: string; value: MongoIndexKeyValue }[]
  unique: boolean
  sparse: boolean
  hidden: boolean
  expireAfterSeconds: number | null
  partialFilterExpression: EJsonObject | null
  collation: EJsonObject | null
  weights: EJsonObject | null
  wildcardProjection: EJsonObject | null
  /** Text, geo, hashed, wildcard, … for the type badge. */
  kind: MongoIndexKind
  raw: EJsonObject
}

export type MongoIndexKind =
  | 'regular'
  | 'compound'
  | 'text'
  | 'geospatial'
  | 'hashed'
  | 'wildcard'
  | 'clustered'

export function listIndexesCommand(collection: string): MongoCommand {
  return { listIndexes: collection }
}

function indexKeyValue(value: EJson): MongoIndexKeyValue {
  if (typeof value === 'string') return value
  const number = numberValue(value)
  return number !== null && number < 0 ? -1 : 1
}

export function parseIndexes(rows: EJsonObject[]): MongoIndex[] {
  return rows.map((row) => {
    const keyDoc = isEJsonObject(row.key) ? row.key : {}
    const key = Object.entries(keyDoc).map(([field, value]) => ({
      field,
      value: indexKeyValue(value),
    }))
    const values = key.map((part) => part.value)
    let kind: MongoIndexKind = key.length > 1 ? 'compound' : 'regular'
    if (values.includes('text')) kind = 'text'
    else if (values.includes('2dsphere') || values.includes('2d'))
      kind = 'geospatial'
    else if (values.includes('hashed')) kind = 'hashed'
    else if (
      key.some((part) => part.field === '$**' || part.field.endsWith('.$**'))
    ) {
      kind = 'wildcard'
    }
    if (row.clustered === true) kind = 'clustered'
    const expire = numberValue(row.expireAfterSeconds)
    return {
      name: typeof row.name === 'string' ? row.name : '',
      key,
      unique: row.unique === true || row.clustered === true,
      sparse: row.sparse === true,
      hidden: row.hidden === true,
      expireAfterSeconds: expire,
      partialFilterExpression: isEJsonObject(row.partialFilterExpression)
        ? row.partialFilterExpression
        : null,
      collation: isEJsonObject(row.collation) ? row.collation : null,
      weights: isEJsonObject(row.weights) ? row.weights : null,
      wildcardProjection: isEJsonObject(row.wildcardProjection)
        ? row.wildcardProjection
        : null,
      kind,
      raw: row,
    }
  })
}

export type CreateIndexInput = {
  key: { field: string; value: MongoIndexKeyValue }[]
  name?: string
  unique?: boolean
  sparse?: boolean
  hidden?: boolean
  expireAfterSeconds?: number
  partialFilterExpression?: EJsonObject
  collation?: EJsonObject
  wildcardProjection?: EJsonObject
  weights?: EJsonObject
  defaultLanguage?: string
}

export function indexKeyDocument(key: CreateIndexInput['key']): MongoCommand {
  const doc: MongoCommand = {}
  for (const part of key) {
    doc[part.field] = part.value
  }
  return doc
}

/** The name the server would give an index: `field_1_other_-1`. */
export function defaultIndexName(key: CreateIndexInput['key']): string {
  return key.map((part) => `${part.field}_${part.value}`).join('_')
}

export function createIndexesCommand(
  collection: string,
  index: CreateIndexInput,
): MongoCommand {
  const spec: MongoCommand = {
    key: indexKeyDocument(index.key),
    name: index.name?.trim() || defaultIndexName(index.key),
  }
  if (index.unique) spec.unique = true
  if (index.sparse) spec.sparse = true
  if (index.hidden) spec.hidden = true
  if (index.expireAfterSeconds !== undefined)
    spec.expireAfterSeconds = index.expireAfterSeconds
  if (
    index.partialFilterExpression &&
    Object.keys(index.partialFilterExpression).length
  ) {
    spec.partialFilterExpression = index.partialFilterExpression
  }
  if (index.collation && Object.keys(index.collation).length)
    spec.collation = index.collation
  if (
    index.wildcardProjection &&
    Object.keys(index.wildcardProjection).length
  ) {
    spec.wildcardProjection = index.wildcardProjection
  }
  if (index.weights && Object.keys(index.weights).length)
    spec.weights = index.weights
  if (index.defaultLanguage) spec.default_language = index.defaultLanguage
  return { createIndexes: collection, indexes: [spec] }
}

export function dropIndexCommand(
  collection: string,
  name: string,
): MongoCommand {
  return { dropIndexes: collection, index: name }
}

export function hideIndexCommand(
  collection: string,
  name: string,
  hidden: boolean,
): MongoCommand {
  return collModCommand(collection, { index: { name, hidden } })
}

export function updateIndexTtlCommand(
  collection: string,
  name: string,
  expireAfterSeconds: number,
): MongoCommand {
  return collModCommand(collection, { index: { name, expireAfterSeconds } })
}

// ------------------------------------------------------------- validation --

export type MongoValidation = {
  validator: EJsonObject | null
  level: 'off' | 'strict' | 'moderate'
  action: 'error' | 'warn' | 'errorAndLog'
}

export function readValidation(options: EJsonObject): MongoValidation {
  const level = options.validationLevel
  const action = options.validationAction
  return {
    validator:
      isEJsonObject(options.validator) && Object.keys(options.validator).length
        ? options.validator
        : null,
    level: level === 'off' || level === 'moderate' ? level : 'strict',
    action: action === 'warn' || action === 'errorAndLog' ? action : 'error',
  }
}

export function updateValidationCommand(
  collection: string,
  validation: { validator: EJsonObject; level: string; action: string },
): MongoCommand {
  return collModCommand(collection, {
    validator: validation.validator,
    validationLevel: validation.level,
    validationAction: validation.action,
  })
}

// ------------------------------------------------------------------ stats --

export type MongoCollectionStats = {
  count: number | null
  size: number | null
  avgObjSize: number | null
  storageSize: number | null
  freeStorageSize: number | null
  totalIndexSize: number | null
  nindexes: number | null
  indexSizes: Record<string, number>
  capped: boolean
  maxSize: number | null
  maxDocuments: number | null
  reads: { ops: number; latencyMicros: number } | null
  writes: { ops: number; latencyMicros: number } | null
  commands: { ops: number; latencyMicros: number } | null
  collectionScans: number | null
}

export function collectionStatsCommand(collection: string): MongoCommand {
  return aggregateCommand(collection, [
    {
      $collStats: {
        storageStats: {},
        count: {},
        latencyStats: { histograms: false },
        queryExecStats: {},
      },
    },
  ])
}

function latency(
  value: EJson | undefined,
): { ops: number; latencyMicros: number } | null {
  if (!isEJsonObject(value)) return null
  return {
    ops: numberValue(value.ops) ?? 0,
    latencyMicros: numberValue(value.latency) ?? 0,
  }
}

export function parseCollectionStats(
  rows: EJsonObject[],
): MongoCollectionStats {
  const row = rows[0] ?? {}
  const storage = isEJsonObject(row.storageStats) ? row.storageStats : {}
  const latencyStats = isEJsonObject(row.latencyStats) ? row.latencyStats : {}
  const exec = isEJsonObject(row.queryExecStats) ? row.queryExecStats : {}
  const scans = isEJsonObject(exec.collectionScans) ? exec.collectionScans : {}
  const indexSizes: Record<string, number> = {}
  if (isEJsonObject(storage.indexSizes)) {
    for (const [name, size] of Object.entries(storage.indexSizes)) {
      indexSizes[name] = numberValue(size) ?? 0
    }
  }
  const count = numberValue(storage.count) ?? numberValue(row.count)
  return {
    count,
    size: numberValue(storage.size),
    avgObjSize: numberValue(storage.avgObjSize),
    storageSize: numberValue(storage.storageSize),
    freeStorageSize: numberValue(storage.freeStorageSize),
    totalIndexSize: numberValue(storage.totalIndexSize),
    nindexes: numberValue(storage.nindexes),
    indexSizes,
    capped: storage.capped === true,
    maxSize: numberValue(storage.maxSize),
    maxDocuments: numberValue(storage.max),
    reads: latency(latencyStats.reads),
    writes: latency(latencyStats.writes),
    commands: latency(latencyStats.commands),
    collectionScans: numberValue(scans.total),
  }
}

export type MongoDatabaseStats = {
  name: string
  collections: number
  views: number
  objects: number
  dataSize: number
  storageSize: number
  indexes: number
  indexSize: number
  totalSize: number
  avgObjSize: number
  fsUsedSize: number | null
  fsTotalSize: number | null
}

/**
 * Collections whose storage one `databaseStorageCommand` reads. Each adds a
 * `$unionWith`, and the API takes commands up to 100 KB.
 */
export const MONGO_STORAGE_BATCH = 200

/**
 * Storage of several collections in one read. The API has no `dbStats`, but
 * `$collStats` runs as the first stage of a `$unionWith` pipeline, so the
 * first collection's stats are followed by each of the others'. Only the
 * first may be a time series collection: anywhere else its buckets view
 * puts a stage before `$collStats`.
 */
export function databaseStorageCommand(collections: string[]): MongoCommand {
  const stages: EJson[] = [
    { $collStats: { storageStats: {} } },
    {
      $project: {
        ns: 1,
        count: '$storageStats.count',
        size: '$storageStats.size',
        storageSize: '$storageStats.storageSize',
        nindexes: '$storageStats.nindexes',
        totalIndexSize: '$storageStats.totalIndexSize',
      },
    },
  ]
  const [first, ...rest] = collections
  return aggregateCommand(first, [
    ...stages,
    ...rest.map((name) => ({ $unionWith: { coll: name, pipeline: stages } })),
  ])
}

/** The database's totals from its collection listing and their storage rows. */
export function parseDatabaseStats(
  name: string,
  collections: MongoCollectionInfo[],
  rows: EJsonObject[],
): MongoDatabaseStats {
  const sum = (key: string) =>
    rows.reduce((total, row) => total + (numberValue(row[key]) ?? 0), 0)
  const objects = sum('count')
  const dataSize = sum('size')
  const storageSize = sum('storageSize')
  const indexSize = sum('totalIndexSize')
  return {
    name,
    collections: collections.filter((item) => item.type !== 'view').length,
    views: collections.filter((item) => item.type === 'view').length,
    objects,
    dataSize,
    storageSize,
    indexes: sum('nindexes'),
    indexSize,
    totalSize: storageSize + indexSize,
    avgObjSize: objects > 0 ? dataSize / objects : 0,
    fsUsedSize: null,
    fsTotalSize: null,
  }
}

/**
 * `validate`. A quick check runs in the background by default (MongoDB
 * 5.0+), so it does not lock the collection exclusively; a full check cannot.
 * A background check reads the last checkpoint, so a collection created since
 * then is not found: see `isValidateBeforeCheckpoint`.
 */
export function validateCollectionCommand(
  collection: string,
  full = false,
  background = !full,
): MongoCommand {
  const command: MongoCommand = { validate: collection, full }
  if (background && !full) command.background = true
  return command
}

/** The error of a background `validate` on a collection the last checkpoint does not hold yet. */
export function isValidateBeforeCheckpoint(error: unknown): boolean {
  const message =
    error instanceof Error
      ? error.message
      : typeof error === 'object' && error !== null && 'message' in error
        ? String(error.message)
        : ''
  return message.includes('does not exist to validate')
}

// ----------------------------------------------------------------- explain --

export type MongoExplainVerbosity =
  | 'queryPlanner'
  | 'executionStats'
  | 'allPlansExecution'

/** Commands `explainCommand` can turn into an explained aggregation. */
export const MONGO_EXPLAINABLE_COMMANDS = [
  'find',
  'aggregate',
  'count',
  'distinct',
] as const

/**
 * The plan of a read. The API has no `explain` command, but it runs an
 * `aggregate` with `explain: true`, which returns the plan the server picks
 * without running it (`queryPlanner` verbosity). A find, count or distinct
 * becomes the same read as a pipeline.
 */
export function explainCommand(command: MongoCommand): MongoCommand {
  const name = Object.keys(command)[0] ?? ''
  const collection = command[name]
  const options: MongoCommand = {}
  for (const key of ['collation', 'hint', 'let', 'comment', 'maxTimeMS']) {
    if (command[key] !== undefined) options[key] = command[key]
  }
  const match = (filter: unknown): EJson[] =>
    isEJsonObject(filter as EJson) && Object.keys(filter as object).length
      ? [{ $match: filter as EJsonObject }]
      : []
  // A find or count reads `0` as no skip and no limit; the stages refuse it.
  const window = (): EJson[] => {
    const stages: EJson[] = []
    const skip = numberValue(command.skip as EJson)
    const limit = numberValue(command.limit as EJson)
    if (skip !== null && skip > 0) stages.push({ $skip: command.skip as EJson })
    if (limit !== null && limit !== 0) {
      stages.push({ $limit: Math.abs(limit) })
    }
    return stages
  }

  switch (name) {
    case 'aggregate': {
      // An explained aggregation returns no cursor and refuses `cursor`.
      const explained: MongoCommand = { ...command, explain: true }
      delete explained.cursor
      return explained
    }
    case 'find': {
      const pipeline: EJson[] = match(command.filter)
      if (
        isEJsonObject(command.sort as EJson) &&
        Object.keys(command.sort as object).length
      ) {
        pipeline.push({ $sort: command.sort as EJsonObject })
      }
      pipeline.push(...window())
      if (
        isEJsonObject(command.projection as EJson) &&
        Object.keys(command.projection as object).length
      ) {
        pipeline.push({ $project: command.projection as EJsonObject })
      }
      return { aggregate: collection, pipeline, explain: true, ...options }
    }
    case 'count': {
      const pipeline: EJson[] = [...match(command.query), ...window()]
      pipeline.push({ $count: 'count' })
      return { aggregate: collection, pipeline, explain: true, ...options }
    }
    case 'distinct':
      return {
        aggregate: collection,
        pipeline: [
          ...match(command.query),
          { $group: { _id: `$${String(command.key)}` } },
        ],
        explain: true,
        ...options,
      }
    default:
      throw new MongoCommandUnavailableError(
        name,
        translate(
          'Only find, aggregate, count and distinct can be explained from the Console, not {name}.',
        ).replace('{name}', `\`${name}\``),
      )
  }
}

// ------------------------------------------------------------- operations --

/**
 * Rows `$currentOp` returns. Only the first batch is read, and its default of
 * 101 would cut off busy databases, so this is above any plan's connection
 * limit. The server still ends a batch at 16 MB.
 */
const CURRENT_OP_BATCH_SIZE = 10_000

/**
 * Operations and connections of the app user. Every client of the database
 * signs in as that user, so these are all of the customer's operations.
 */
export function currentOpCommand(
  options: {
    idle?: boolean
    idleSessions?: boolean
    filter?: EJsonObject
  } = {},
): MongoCommand {
  const pipeline: EJson[] = [
    {
      $currentOp: {
        allUsers: false,
        idleConnections: options.idle ?? true,
        idleSessions: options.idleSessions ?? false,
        localOps: false,
      },
    },
  ]
  if (options.filter && Object.keys(options.filter).length) {
    pipeline.push({ $match: options.filter })
  }
  return aggregateCommand(1, pipeline, {
    $db: MONGO_ADMIN_DATABASE,
    maxTimeMS: 5_000,
    batchSize: CURRENT_OP_BATCH_SIZE,
  })
}

export function killOpCommand(opid: EJson): MongoCommand {
  return { killOp: 1, op: opid, $db: MONGO_ADMIN_DATABASE }
}

/**
 * Whether a `killOp` failed as unauthorized: a 403, or MongoDB's "not
 * authorized" passed through as a failed command. Without the `killop`
 * privilege, MongoDB answers so for an opid it does not know, which is an
 * operation that has already finished.
 */
export function isKillOpUnauthorized(error: unknown): boolean {
  if (typeof error !== 'object' || error === null) return false
  const { code, message } = error as { code?: unknown; message?: unknown }
  return (
    code === 403 ||
    (typeof message === 'string' && message.includes('not authorized'))
  )
}

export type MongoCurrentOp = {
  opid: EJson | null
  /** `opid` as text, for keys and display. */
  id: string
  type: string
  active: boolean
  op: string
  ns: string
  collection: string
  command: EJsonObject | null
  planSummary: string | null
  secsRunning: number | null
  microsecsRunning: number | null
  client: string | null
  appName: string | null
  driver: string | null
  connectionId: number | null
  desc: string | null
  waitingForLock: boolean
  currentOpTime: string | null
  /** Ops the Console sent itself (the SQL API sidecar). */
  internal: boolean
  raw: EJsonObject
}

/** `appName` the SQL API sidecar connects with. */
export const MONGO_SQL_API_APP_NAME = 'appwrite-sql-api'

export function parseCurrentOps(rows: EJsonObject[]): MongoCurrentOp[] {
  return rows.map((row) => {
    const clientMetadata = isEJsonObject(row.clientMetadata)
      ? row.clientMetadata
      : {}
    const driver = isEJsonObject(clientMetadata.driver)
      ? clientMetadata.driver
      : {}
    const appName =
      typeof row.appName === 'string'
        ? row.appName
        : isEJsonObject(clientMetadata.application) &&
            typeof clientMetadata.application.name === 'string'
          ? clientMetadata.application.name
          : null
    const ns = typeof row.ns === 'string' ? row.ns : ''
    const dot = ns.indexOf('.')
    const command = isEJsonObject(row.command) ? row.command : null
    const id =
      row.opid === undefined ? '' : String(numberValue(row.opid) ?? row.opid)
    return {
      opid: row.opid ?? null,
      id,
      type: typeof row.type === 'string' ? row.type : 'op',
      active: row.active === true,
      op: typeof row.op === 'string' ? row.op : '',
      ns,
      collection: dot === -1 ? '' : ns.slice(dot + 1),
      command,
      planSummary: typeof row.planSummary === 'string' ? row.planSummary : null,
      secsRunning: numberValue(row.secs_running),
      microsecsRunning: numberValue(row.microsecs_running),
      client: typeof row.client === 'string' ? row.client : null,
      appName,
      driver:
        typeof driver.name === 'string'
          ? `${driver.name}${typeof driver.version === 'string' ? ` ${driver.version}` : ''}`
          : null,
      connectionId: numberValue(row.connectionId),
      desc: typeof row.desc === 'string' ? row.desc : null,
      waitingForLock: row.waitingForLock === true,
      currentOpTime:
        typeof row.currentOpTime === 'string' ? row.currentOpTime : null,
      internal:
        appName === MONGO_SQL_API_APP_NAME ||
        (command !== null &&
          '$currentOp' in (firstPipelineStage(command) ?? {})),
      raw: row,
    }
  })
}

function firstPipelineStage(command: EJsonObject): EJsonObject | null {
  const pipeline = command.pipeline
  return Array.isArray(pipeline) && isEJsonObject(pipeline[0])
    ? pipeline[0]
    : null
}

// --------------------------------------------------------------- profiler --

export type MongoProfilerLevel = 0 | 1 | 2

export type MongoProfilerStatus = {
  level: MongoProfilerLevel
  slowms: number
  sampleRate: number
  filter: EJsonObject | null
}

export function profilerStatusCommand(): MongoCommand {
  return { profile: -1 }
}

export function parseProfilerStatus(
  reply: EJsonObject | undefined,
): MongoProfilerStatus {
  const level = numberValue(reply?.was) ?? 0
  return {
    level: level === 1 || level === 2 ? level : 0,
    slowms: numberValue(reply?.slowms) ?? 100,
    sampleRate: numberValue(reply?.sampleRate) ?? 1,
    filter: isEJsonObject(reply?.filter) ? reply.filter : null,
  }
}

export function updateProfilerCommand(status: {
  level: MongoProfilerLevel
  slowms: number
  sampleRate: number
}): MongoCommand {
  return {
    profile: status.level,
    slowms: status.slowms,
    // MongoDB 8 takes an int or a double here; send a double, the type it
    // reports back, without rounding the rate.
    sampleRate: double(status.sampleRate),
  }
}

export type MongoProfilerEntry = {
  ts: number | null
  op: string
  ns: string
  collection: string
  millis: number
  planSummary: string | null
  docsExamined: number | null
  keysExamined: number | null
  nreturned: number | null
  responseLength: number | null
  command: EJsonObject | null
  appName: string | null
  raw: EJsonObject
}

export function profilerEntriesCommand(options: {
  limit: number
  collection?: string
  minMillis?: number
  databaseName: string
}): MongoCommand {
  const filter: MongoCommand = {
    // Leave out the profiler's own reads and the Console's catalog commands.
    'command.find': { $ne: 'system.profile' },
    ns: { $ne: `${options.databaseName}.system.profile` },
  }
  if (options.collection)
    filter.ns = `${options.databaseName}.${options.collection}`
  if (options.minMillis) filter.millis = { $gte: options.minMillis }
  return findCommand('system.profile', {
    filter: filter as EJsonObject,
    sort: { ts: { $numberInt: '-1' } },
    limit: options.limit,
  })
}

export function parseProfilerEntries(
  rows: EJsonObject[],
): MongoProfilerEntry[] {
  return rows.map((row) => {
    const ns = typeof row.ns === 'string' ? row.ns : ''
    const dot = ns.indexOf('.')
    const ts =
      isEJsonObject(row.ts) && isEJsonObject(row.ts.$date)
        ? Number(row.ts.$date.$numberLong)
        : null
    return {
      ts,
      op: typeof row.op === 'string' ? row.op : '',
      ns,
      collection: dot === -1 ? ns : ns.slice(dot + 1),
      millis: numberValue(row.millis) ?? 0,
      planSummary: typeof row.planSummary === 'string' ? row.planSummary : null,
      docsExamined: numberValue(row.docsExamined),
      keysExamined: numberValue(row.keysExamined),
      nreturned: numberValue(row.nreturned),
      responseLength: numberValue(row.responseLength),
      command: isEJsonObject(row.command) ? row.command : null,
      appName: typeof row.appName === 'string' ? row.appName : null,
      raw: row,
    }
  })
}

/** Reads a profiler entry can show the plan of again. */
const PROFILED_READS = new Set(['find', 'aggregate', 'count', 'distinct'])

/** Fields a driver adds to a command that explain does not take. */
const DRIVER_FIELDS = new Set([
  'lsid',
  'txnNumber',
  'autocommit',
  'startTransaction',
  'readConcern',
  'writeConcern',
  'apiVersion',
  'apiStrict',
  'apiDeprecationErrors',
  // Rejected on views, where the read runs as an aggregation.
  'singleBatch',
])

/**
 * A recorded command as the application wrote it: without the session,
 * transaction and routing fields its driver added.
 */
export function withoutDriverFields(command: EJsonObject): EJsonObject {
  const written: EJsonObject = {}
  for (const [key, value] of Object.entries(command)) {
    if (key.startsWith('$') || DRIVER_FIELDS.has(key)) continue
    written[key] = value
  }
  return written
}

/**
 * The read a profiler entry recorded, ready to explain again. Null for
 * writes, cursors and pipelines that write with `$out` or `$merge`.
 */
export function profiledRead(command: EJsonObject | null): MongoCommand | null {
  if (!command) return null
  const name = Object.keys(command)[0]
  if (!name || !PROFILED_READS.has(name)) return null
  if (name === 'aggregate') {
    const stages = Array.isArray(command.pipeline) ? command.pipeline : []
    if (
      stages.some(
        (stage) =>
          isEJsonObject(stage) &&
          MONGO_WRITE_STAGES.some((write) => write in stage),
      )
    ) {
      return null
    }
  }
  return withoutDriverFields(command)
}

// ------------------------------------------------------------------ sample --

export function sampleCommand(
  collection: string,
  size: number,
  filter: EJsonObject = {},
): MongoCommand {
  const pipeline: EJson[] = []
  if (Object.keys(filter).length) pipeline.push({ $match: filter })
  pipeline.push({ $sample: { size: { $numberInt: String(size) } } })
  return aggregateCommand(collection, pipeline, { batchSize: size })
}

// ------------------------------------------------------------------ server --

export function helloCommand(): MongoCommand {
  return { hello: 1 }
}

/** True when a value is a plain document a field can descend into. */
export function isPlainDocument(
  value: EJson | undefined,
): value is EJsonObject {
  return isEJsonObject(value) && bsonType(value) === 'object'
}
