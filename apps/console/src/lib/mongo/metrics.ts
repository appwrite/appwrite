/**
 * Monitor and Connections data for dedicated MongoDB databases, read from
 * command replies: `$currentOp` rows (parsed by `parseCurrentOps`),
 * `$collStats` per collection and `hello`. The hooks in
 * `react-query/hooks/mongo-metrics.ts` run the commands.
 *
 * The app user has no `clusterMonitor`, so `serverStatus` and `top` are out
 * of reach: connection counts come from `$currentOp`, read and write totals
 * from each collection's `latencyStats`, and the server's start from the
 * process id `hello` reports.
 */
import type {
  MongoCollectionStats,
  MongoCollectionType,
  MongoCurrentOp,
} from './commands'
import { localizeDigits } from '@/lib/i18n/currency'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { dateMillis, isEJsonObject, toRelaxed, type EJsonObject } from './ejson'

// ------------------------------------------------------------- connections --

/** Ops running longer than this count as long-running. */
export const MONGO_LONG_RUNNING_SECONDS = 5

/** `waiting`: running, but blocked on a lock another op holds. */
export type MongoConnectionState = 'active' | 'idle' | 'waiting'

export type MongoConnectionFilter =
  | 'all'
  | MongoConnectionState
  | 'long-running'

export function mongoConnectionState(op: MongoCurrentOp): MongoConnectionState {
  if (op.waitingForLock) return 'waiting'
  return op.active ? 'active' : 'idle'
}

/** Seconds the connection's op has been running; null when it is idle. */
export function mongoRunningSeconds(op: MongoCurrentOp): number | null {
  if (!op.active) return null
  if (op.microsecsRunning != null) return op.microsecsRunning / 1_000_000
  return op.secsRunning
}

export function isLongRunningMongoOp(op: MongoCurrentOp): boolean {
  const seconds = mongoRunningSeconds(op)
  return seconds != null && seconds > MONGO_LONG_RUNNING_SECONDS
}

/** The connection as the server logs it: `conn42`. */
export function mongoConnectionLabel(op: MongoCurrentOp): string {
  if (op.desc) return op.desc
  return op.connectionId != null ? `conn${op.connectionId}` : '-'
}

/** Row key that stays the same across refreshes. */
export function mongoConnectionKey(op: MongoCurrentOp): string {
  if (op.connectionId != null) return `conn${op.connectionId}`
  if (op.desc) return op.desc
  return `op${op.id}`
}

function clientMetadata(op: MongoCurrentOp): EJsonObject {
  return isEJsonObject(op.raw.clientMetadata) ? op.raw.clientMetadata : {}
}

/**
 * Driver name and version from the client's handshake. Libraries built on a
 * driver add theirs after a `|` (`nodejs|mongoose`, `6.22.0|8.9.5`), shown
 * here as `nodejs 6.22.0 · mongoose 8.9.5`.
 */
export function formatMongoDriver(op: MongoCurrentOp): string | null {
  const driver = clientMetadata(op).driver
  if (!isEJsonObject(driver) || typeof driver.name !== 'string') return null
  const versions =
    typeof driver.version === 'string' ? driver.version.split('|') : []
  const label = driver.name
    .split('|')
    .map((name, index) =>
      [name.trim(), versions[index]?.trim()].filter(Boolean).join(' '),
    )
    .filter(Boolean)
    .join(' · ')
  return label || null
}

/** Runtime the client reported, such as `Node.js v22.11.0, LE`. */
export function mongoClientPlatform(op: MongoCurrentOp): string | null {
  const platform = clientMetadata(op).platform
  return typeof platform === 'string' && platform.trim()
    ? platform.trim()
    : null
}

/** Operating system the client reported, such as `linux x86_64`. */
export function mongoClientOs(op: MongoCurrentOp): string | null {
  const os = clientMetadata(op).os
  if (!isEJsonObject(os)) return null
  const name =
    typeof os.name === 'string'
      ? os.name
      : typeof os.type === 'string'
        ? os.type
        : null
  const architecture =
    typeof os.architecture === 'string' ? os.architecture : null
  return [name, architecture].filter(Boolean).join(' ') || null
}

/** The command the op runs (`find`, `aggregate`, `count`), else its kind. */
export function mongoOperationName(op: MongoCurrentOp): string | null {
  const name = op.command ? Object.keys(op.command)[0] : undefined
  if (name) return name
  return op.op && op.op !== 'none' ? op.op : null
}

/**
 * The op's command without what drivers add to every call: the session
 * (`lsid`) and `$`-prefixed fields such as `$db` and `$clusterTime`.
 */
export function mongoCommandPreview(op: MongoCurrentOp): EJsonObject | null {
  if (!op.command) return null
  const preview: EJsonObject = {}
  for (const [key, value] of Object.entries(op.command)) {
    if (key.startsWith('$') || key === 'lsid') continue
    preview[key] = value
  }
  return Object.keys(preview).length > 0 ? preview : null
}

/** The collection the op works on; commands on the database itself have none. */
export function mongoOperationCollection(op: MongoCurrentOp): string | null {
  if (!op.collection || op.collection.startsWith('$')) return null
  return op.collection
}

/** Running operations first, longest first; then idle connections, oldest first. */
export function compareMongoConnections(
  a: MongoCurrentOp,
  b: MongoCurrentOp,
): number {
  if (a.active !== b.active) return a.active ? -1 : 1
  if (a.active) {
    return (mongoRunningSeconds(b) ?? 0) - (mongoRunningSeconds(a) ?? 0)
  }
  if (a.connectionId == null || b.connectionId == null) {
    return a.connectionId == null ? (b.connectionId == null ? 0 : 1) : -1
  }
  return a.connectionId - b.connectionId
}

export function matchesMongoConnectionSearch(
  op: MongoCurrentOp,
  search: string,
): boolean {
  const needle = search.trim().toLowerCase()
  if (!needle) return true
  return [
    mongoConnectionLabel(op),
    op.id,
    op.client,
    op.appName,
    formatMongoDriver(op),
    op.ns,
    mongoOperationName(op),
  ].some((value) => value?.toLowerCase().includes(needle))
}

export function matchesMongoConnectionFilter(
  op: MongoCurrentOp,
  filter: MongoConnectionFilter,
): boolean {
  if (filter === 'all') return true
  if (filter === 'long-running') return isLongRunningMongoOp(op)
  return mongoConnectionState(op) === filter
}

export type MongoConnectionApp = {
  /** The app name, else the driver for clients that send none. */
  label: string
  source: 'app' | 'driver' | 'unknown'
  count: number
}

export type MongoConnectionSummary = {
  /** Client connections, not counting the Console's own. */
  total: number
  states: Record<MongoConnectionState, number>
  /** Most connections first. */
  apps: MongoConnectionApp[]
  longRunning: number
}

export function summarizeMongoConnections(
  ops: MongoCurrentOp[],
): MongoConnectionSummary {
  const states: Record<MongoConnectionState, number> = {
    active: 0,
    idle: 0,
    waiting: 0,
  }
  const apps = new Map<string, MongoConnectionApp>()
  let total = 0
  let longRunning = 0
  for (const op of ops) {
    if (op.internal) continue
    total += 1
    states[mongoConnectionState(op)] += 1
    if (isLongRunningMongoOp(op)) longRunning += 1
    const driver = formatMongoDriver(op)
    const app: Omit<MongoConnectionApp, 'count'> = op.appName
      ? { label: op.appName, source: 'app' }
      : driver
        ? { label: driver, source: 'driver' }
        : { label: 'Unknown', source: 'unknown' }
    const key = `${app.source}:${app.label}`
    const entry = apps.get(key)
    if (entry) entry.count += 1
    else apps.set(key, { ...app, count: 1 })
  }
  return {
    total,
    states,
    apps: [...apps.values()].sort((a, b) => b.count - a.count),
    longRunning,
  }
}

/** The `$currentOp` document as relaxed Extended JSON, for copying. */
export function serializeMongoConnection(op: MongoCurrentOp): string {
  return JSON.stringify(toRelaxed(op.raw), null, 2)
}

/** `120ms`, `12s`, `3m 4s`, `2h 5m`. */
export function formatMongoDuration(seconds: number | null): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) return '-'
  if (seconds < 1) return `${Math.round(seconds * 1000)}ms`
  const total = Math.floor(seconds)
  if (total < 60) return `${total}s`
  const minutes = Math.floor(total / 60)
  const rest = total % 60
  if (minutes < 60) return rest > 0 ? `${minutes}m ${rest}s` : `${minutes}m`
  const hours = Math.floor(minutes / 60)
  const restMinutes = minutes % 60
  return restMinutes > 0 ? `${hours}h ${restMinutes}m` : `${hours}h`
}

// ------------------------------------------------------------------ server --

export type MongoServer = {
  /** When the `mongod` process started, in milliseconds. */
  startedAt: number | null
  /** Seconds since then, by the server's clock. */
  uptimeSeconds: number | null
}

/**
 * Server start from a `hello` reply. `topologyVersion.processId` is an
 * ObjectId the server makes as it starts, and an ObjectId begins with its
 * creation time in seconds: the 8 hex digits in front.
 */
export function parseMongoServer(
  hello: EJsonObject | undefined,
  now = Date.now(),
): MongoServer {
  const topology = isEJsonObject(hello?.topologyVersion)
    ? hello.topologyVersion
    : {}
  const processId = isEJsonObject(topology.processId)
    ? topology.processId.$oid
    : null
  const seconds =
    typeof processId === 'string' && processId.length === 24
      ? Number(`0x${processId.slice(0, 8)}`)
      : Number.NaN
  const startedAt =
    Number.isFinite(seconds) && seconds > 0 ? seconds * 1000 : null
  const localTime = dateMillis(hello?.localTime) ?? now
  return {
    startedAt,
    uptimeSeconds:
      startedAt != null ? Math.max(0, (localTime - startedAt) / 1000) : null,
  }
}

/** `12d 4h`, `5h 12m`, `8m`, `< 1m`. */
export function formatMongoUptime(seconds: number | null): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) return '-'
  const days = Math.floor(seconds / 86_400)
  const hours = Math.floor((seconds % 86_400) / 3_600)
  const minutes = Math.floor((seconds % 3_600) / 60)
  if (days > 0) return hours > 0 ? `${days}d ${hours}h` : `${days}d`
  if (hours > 0) return minutes > 0 ? `${hours}h ${minutes}m` : `${hours}h`
  if (minutes > 0) return `${minutes}m`
  return '< 1m'
}

// ------------------------------------------------------------- collections --

export type MongoCollectionActivity = {
  name: string
  type: MongoCollectionType
  stats: MongoCollectionStats
}

export type MongoDatabaseActivity = {
  collections: MongoCollectionActivity[]
  /** The database has more collections than were read. */
  truncated: boolean
}

/** Rows in each collection ranking. */
export const MONGO_RANKED_COLLECTIONS = 12

/** What a collection takes on disk: its data files and its indexes. */
export function mongoCollectionDiskSize(stats: MongoCollectionStats): number {
  return (stats.storageSize ?? 0) + (stats.totalIndexSize ?? 0)
}

/** Collections with the highest positive `value`, highest first. */
export function rankMongoCollections(
  collections: MongoCollectionActivity[],
  value: (collection: MongoCollectionActivity) => number,
): MongoCollectionActivity[] {
  return collections
    .filter((collection) => value(collection) > 0)
    .sort((a, b) => value(b) - value(a))
    .slice(0, MONGO_RANKED_COLLECTIONS)
}

export type MongoLatencyTotal = {
  ops: number
  /** Average time per op, in microseconds. */
  averageMicros: number | null
}

/**
 * Reads and writes across collections from `latencyStats`, which count from
 * the server's start.
 */
export function summarizeMongoLatency(collections: MongoCollectionActivity[]): {
  reads: MongoLatencyTotal
  writes: MongoLatencyTotal
} {
  const total = (kind: 'reads' | 'writes'): MongoLatencyTotal => {
    let ops = 0
    let micros = 0
    for (const { stats } of collections) {
      const latency = stats[kind]
      if (!latency) continue
      ops += latency.ops
      micros += latency.latencyMicros
    }
    return { ops, averageMicros: ops > 0 ? micros / ops : null }
  }
  return { reads: total('reads'), writes: total('writes') }
}

/** `0.42ms`, `3.4ms`, `58ms`. */
export function formatMongoLatency(micros: number | null): string {
  if (micros == null || !Number.isFinite(micros) || micros < 0) return '-'
  const ms = micros / 1000
  if (ms < 1) return `${localizeDigits(ms.toFixed(2))}ms`
  if (ms < 10) return `${localizeDigits(ms.toFixed(1))}ms`
  return `${Math.round(ms).toLocaleString(getIntlLocale())}ms`
}
