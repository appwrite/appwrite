import { useMemo } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  getDedicatedDatabaseCapacitySignals,
  getDedicatedDatabaseCapacityUpgrade,
  type DedicatedDatabaseCapacitySignal,
} from '@/lib/databases/dedicated-database-capacity'
import { planSupportsDedicatedDatabases } from '@/lib/databases/dedicated-database-plan'
import { dedicatedDatabaseSourceFromEngine } from '@/lib/databases/dedicated-database-source'
import { isDedicatedDatabaseReady } from '@/lib/databases/dedicated-database-status'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import { getDefaultUsageChartDateRange } from '@/lib/usage/usage-date-range'
import {
  billingPlansQueryOptions,
  useDatabaseSpecifications,
  useDedicatedDatabaseCpuChart,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'

type CapacityDatabase = {
  status?: string | null
  replicas?: number | null
  cpu?: number | null
  specification?: string | null
}

type UseDedicatedDatabaseCapacityInput = {
  projectId: string
  databaseId: string
  database: CapacityDatabase | null | undefined
  engine: 'postgresql' | 'mysql'
}

/**
 * What a ready PostgreSQL or MySQL database has outgrown over the last 24
 * hours, read from the same CPU gauge as the Monitor page, and where an
 * upgrade goes. The primary is measured, as the Monitor page does once there
 * are replicas.
 */
export function useDedicatedDatabaseCapacity({
  projectId,
  databaseId,
  database,
  engine,
}: UseDedicatedDatabaseCapacityInput) {
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { plan } = useOrganizationPlan(project?.teamId)

  const supported =
    features.usageStats &&
    isDedicatedDatabaseReady(database?.status) &&
    planSupportsDedicatedDatabases(plan) === true
  const ordinal = (database?.replicas ?? 0) > 0 ? 0 : undefined

  const cpu = useDedicatedDatabaseCpuChart(
    projectId,
    databaseId,
    getDefaultUsageChartDateRange(),
    supported,
    DEFAULT_USAGE_CHART_INTERVAL,
    ordinal,
  )

  const cpuSamples = useMemo(
    () => (cpu.data?.chartPoints ?? []).map((point) => point.total),
    [cpu.data?.chartPoints],
  )

  const millicores = database?.cpu
  const signals = useMemo<DedicatedDatabaseCapacitySignal[]>(
    () =>
      supported
        ? getDedicatedDatabaseCapacitySignals({ cpu: cpuSamples }, millicores)
        : [],
    [supported, cpuSamples, millicores],
  )

  const source = useMemo(
    () => dedicatedDatabaseSourceFromEngine(engine),
    [engine],
  )
  const { data: specifications } = useDatabaseSpecifications(
    signals.length > 0 ? projectId : null,
    source,
  )
  const { data: billingPlans } = useQuery({
    ...billingPlansQueryOptions(),
    enabled: features.billing && signals.length > 0,
  })
  const plans = useMemo(
    () => Object.values(billingPlans?.plans ?? {}),
    [billingPlans?.plans],
  )
  const upgrade = specifications
    ? getDedicatedDatabaseCapacityUpgrade({
        specifications: specifications.specifications,
        current: database?.specification,
        plan,
        plans,
      })
    : null

  return { signals, upgrade, organizationId: project?.teamId ?? null }
}
