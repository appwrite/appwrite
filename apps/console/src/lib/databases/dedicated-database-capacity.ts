/** Reasons a database has outgrown its compute tier, in banner order. */
export type DedicatedDatabaseCapacitySignal = 'cpu'

/** Where the upgrade prompt sends people. */
export type DedicatedDatabaseCapacityUpgrade = 'compute' | 'plan'

/** A CPU sample at or above this share of the tier's cores counts as busy. */
export const DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT = 90

/** The share of the last 24 hours of CPU samples that must be busy. */
export const DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE = 0.2

const MILLICORES_PER_CORE = 1000

const PERCENT = 100

const DEDICATED_DB_CAPACITY_DESCRIPTIONS: Record<
  DedicatedDatabaseCapacitySignal,
  string
> = {
  cpu: 'CPU was at {busy}% or more for at least {share}% of the last 24 hours.',
}

/** The banner line for a signal, with the thresholds filled in. */
export function describeDedicatedDatabaseCapacitySignal(
  signal: DedicatedDatabaseCapacitySignal,
  translate: (text: string) => string,
): string {
  return translate(DEDICATED_DB_CAPACITY_DESCRIPTIONS[signal])
    .replace('{busy}', String(DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT))
    .replace(
      '{share}',
      String(Math.round(DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE * PERCENT)),
    )
}

/** The gauges a capacity decision reads. Memory is never one of them. */
type CapacitySamples = {
  /** CPU as a percent of one core, as the gauge stores it. */
  cpu: readonly number[]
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

/** What a database is running out of. */
export function getDedicatedDatabaseCapacitySignals(
  samples: CapacitySamples,
  millicores: number | null | undefined,
): DedicatedDatabaseCapacitySignal[] {
  return isDedicatedDatabaseCpuSaturated(samples.cpu, millicores) ? ['cpu'] : []
}

type ListedSpecification = {
  slug: string
  enabled: boolean
}

type RankedPlan = {
  order: number
  selfService?: boolean
}

type CapacityUpgradeInput = {
  /** Listed smallest first, as the compute settings page shows them. */
  specifications: readonly ListedSpecification[]
  current: string | null | undefined
  plan: RankedPlan | null | undefined
  plans: readonly RankedPlan[]
}

/** Whether the organization can move itself to a larger plan. */
export function hasDedicatedDatabaseCapacityPlanUpgrade(
  plan: RankedPlan | null | undefined,
  plans: readonly RankedPlan[],
): boolean {
  if (!plan || plan.selfService === false) return false
  return plans.some(
    (candidate) =>
      candidate.selfService !== false && candidate.order > plan.order,
  )
}

/**
 * A larger tier the plan allows means a compute upgrade. A larger tier only a
 * larger plan unlocks means a plan upgrade, when there is a larger plan to
 * move to. On the largest tier there is, there is nothing to upgrade.
 */
export function getDedicatedDatabaseCapacityUpgrade({
  specifications,
  current,
  plan,
  plans,
}: CapacityUpgradeInput): DedicatedDatabaseCapacityUpgrade | null {
  const index = specifications.findIndex(
    (specification) => specification.slug === current,
  )
  if (index === -1) return 'compute'
  const larger = specifications.slice(index + 1)
  if (larger.some((specification) => specification.enabled)) return 'compute'
  if (larger.length > 0 && hasDedicatedDatabaseCapacityPlanUpgrade(plan, plans))
    return 'plan'
  return null
}

/**
 * Dismissal is per set of signals: dismissing one prompt does not hide a
 * later prompt for a different signal.
 */
export function dedicatedDatabaseCapacityBannerId(
  databaseId: string,
  signals: readonly DedicatedDatabaseCapacitySignal[],
): string {
  return `dedicated-db-capacity-${databaseId}-${signals.join('.')}`
}
