/** Reasons a database has outgrown its compute tier, in banner order. */
export type DedicatedDatabaseCapacitySignal = 'cpu' | 'connections'

/** Where the upgrade prompt sends people. */
export type DedicatedDatabaseCapacityUpgrade = 'compute' | 'plan'

/** A CPU sample at or above this share of the tier's cores counts as busy. */
export const DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT = 90

/** The share of the last 24 hours of CPU samples that must be busy. */
export const DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE = 0.2

/** The share of the engine's connection limit the 24 hour peak must reach. */
export const DEDICATED_DB_CAPACITY_CONNECTION_LIMIT_SHARE = 0.8

const MILLICORES_PER_CORE = 1000

export const DEDICATED_DB_CAPACITY_DESCRIPTIONS: Record<
  DedicatedDatabaseCapacitySignal,
  string
> = {
  cpu: 'CPU was at 90% or more for at least a fifth of the last 24 hours.',
  connections:
    'Connections reached 80% of the database connection limit in the last 24 hours.',
}

type CapacitySamples = {
  cpu: readonly number[]
  connections: readonly number[]
}

type CapacityLimits = {
  /** CPU allocated to the database, in millicores. */
  millicores: number | null | undefined
  /**
   * The engine's own `max_connections`. The connections gauge counts the
   * engine's busy backends, so it is compared with this, never with the
   * pooler's client ceiling (`networkMaxConnections`).
   */
  connectionLimit: number | null | undefined
}

/**
 * Whether the CPU was busy for enough of the window. Samples are a percent
 * of one core (a pegged 2 core database reads 200), so each is scaled to the
 * tier's cores first.
 */
export function isDedicatedDatabaseCpuSaturated(
  samples: readonly number[],
  millicores: number | null | undefined,
): boolean {
  if (samples.length === 0 || !millicores || millicores <= 0) return false
  const cores = millicores / MILLICORES_PER_CORE
  const busy = samples.filter(
    (sample) => sample / cores >= DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT,
  ).length
  return busy / samples.length >= DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE
}

export function isDedicatedDatabaseNearConnectionLimit(
  samples: readonly number[],
  connectionLimit: number | null | undefined,
): boolean {
  if (samples.length === 0 || !connectionLimit || connectionLimit <= 0) {
    return false
  }
  const peak = samples.reduce((highest, sample) => Math.max(highest, sample), 0)
  return peak >= connectionLimit * DEDICATED_DB_CAPACITY_CONNECTION_LIMIT_SHARE
}

/** What a database is running out of. Memory is never a signal. */
export function getDedicatedDatabaseCapacitySignals(
  samples: CapacitySamples,
  limits: CapacityLimits,
): DedicatedDatabaseCapacitySignal[] {
  const signals: DedicatedDatabaseCapacitySignal[] = []
  if (isDedicatedDatabaseCpuSaturated(samples.cpu, limits.millicores)) {
    signals.push('cpu')
  }
  if (
    isDedicatedDatabaseNearConnectionLimit(
      samples.connections,
      limits.connectionLimit,
    )
  ) {
    signals.push('connections')
  }
  return signals
}

type ListedSpecification = {
  slug: string
  enabled: boolean
}

/**
 * A larger tier the plan allows means a compute upgrade. On the plan's
 * largest tier only a plan change helps. Specifications are listed smallest
 * first, as the compute settings page shows them.
 */
export function getDedicatedDatabaseCapacityUpgrade(
  specifications: readonly ListedSpecification[],
  current: string | null | undefined,
): DedicatedDatabaseCapacityUpgrade {
  const index = specifications.findIndex(
    (specification) => specification.slug === current,
  )
  if (index === -1) return 'compute'
  return specifications
    .slice(index + 1)
    .some((specification) => specification.enabled)
    ? 'compute'
    : 'plan'
}

/**
 * Dismissal is per set of signals: dismissing a CPU prompt does not hide a
 * later connections prompt.
 */
export function dedicatedDatabaseCapacityBannerId(
  databaseId: string,
  signals: readonly DedicatedDatabaseCapacitySignal[],
): string {
  return `dedicated-db-capacity-${databaseId}-${signals.join('.')}`
}
