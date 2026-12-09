import { useMemo } from 'react'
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
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import {
  useDatabaseSpecifications,
  useDedicatedDatabaseConnectionsChart,
  useDedicatedDatabaseCpuChart,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import { useDedicatedDatabaseStatus } from '@/lib/react-query/hooks/dedicated-database-status'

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
 * hours, read from the same gauges as the Monitor page, and where an upgrade
 * goes. The primary is measured, as the Monitor page does once there are
 * replicas.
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
  const dateRange = useMemo(() => getStableUsageChartDateRange(), [])
  const ordinal = (database?.replicas ?? 0) > 0 ? 0 : undefined

  const cpu = useDedicatedDatabaseCpuChart(
    projectId,
    databaseId,
    dateRange,
    supported,
    DEFAULT_USAGE_CHART_INTERVAL,
    ordinal,
  )
  const connections = useDedicatedDatabaseConnectionsChart(
    projectId,
    databaseId,
    dateRange,
    supported,
    DEFAULT_USAGE_CHART_INTERVAL,
    ordinal,
  )

  const cpuSamples = useMemo(
    () => (cpu.data?.chartPoints ?? []).map((point) => point.total),
    [cpu.data?.chartPoints],
  )
  const connectionSamples = useMemo(
    () => (connections.data?.chartPoints ?? []).map((point) => point.total),
    [connections.data?.chartPoints],
  )

  const busy = connectionSamples.some((sample) => sample > 0)
  const status = useDedicatedDatabaseStatus(
    projectId,
    databaseId,
    engine,
    supported && busy,
  )
  const connectionLimit = status.data?.connections?.max ?? null

  const millicores = database?.cpu
  const signals = useMemo<DedicatedDatabaseCapacitySignal[]>(
    () =>
      supported
        ? getDedicatedDatabaseCapacitySignals(
            { cpu: cpuSamples, connections: connectionSamples },
            { millicores, connectionLimit },
          )
        : [],
    [supported, cpuSamples, connectionSamples, millicores, connectionLimit],
  )

  const source = useMemo(
    () => dedicatedDatabaseSourceFromEngine(engine),
    [engine],
  )
  const { data: specifications } = useDatabaseSpecifications(
    signals.length > 0 ? projectId : null,
    source,
  )
  const upgrade = specifications
    ? getDedicatedDatabaseCapacityUpgrade(
        specifications.specifications,
        database?.specification,
      )
    : null

  return { signals, upgrade, organizationId: project?.teamId ?? null }
}
