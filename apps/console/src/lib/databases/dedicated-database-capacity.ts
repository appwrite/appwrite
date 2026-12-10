import type {
  GaugeChartPoint,
  UsageChartPoint,
} from '@/lib/usage/usage-events-common'

export type DedicatedDatabaseCapacitySignal = 'cpu'

export type DedicatedDatabaseCapacityUpgrade = 'compute' | 'plan'

export const DEDICATED_DB_CAPACITY_CPU_BUSY_PERCENT = 90

export const DEDICATED_DB_CAPACITY_CPU_BUSY_SAMPLE_SHARE = 0.2

const MILLICORES_PER_CORE = 1000

const PERCENT = 100

const DEDICATED_DB_CAPACITY_DESCRIPTIONS: Record<
  DedicatedDatabaseCapacitySignal,
  string
> = {
  cpu: 'CPU was at {busy}% or more for at least {share}% of the last 24 hours.',
}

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

type CapacitySamples = {
  cpu: readonly number[]
}

export function isDedicatedDatabaseCpuSaturated(
  // Percent of one core: a pegged 2 core database reads 200.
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

function isSampled(point: UsageChartPoint): point is GaugeChartPoint {
  return 'sampled' in point && point.sampled === true
}

export function getDedicatedDatabaseCpuSamples(
  points: readonly UsageChartPoint[],
): number[] {
  return points.filter(isSampled).map((point) => point.total)
}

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
  specifications: readonly ListedSpecification[]
  current: string | null | undefined
  plan: RankedPlan | null | undefined
  plans: readonly RankedPlan[]
}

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

export function dedicatedDatabaseCapacityBannerId(
  databaseId: string,
  signals: readonly DedicatedDatabaseCapacitySignal[],
): string {
  return `dedicated-db-capacity-${databaseId}-${signals.join('.')}`
}
