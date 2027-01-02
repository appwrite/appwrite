import { useCallback, useEffect, useMemo, useState } from 'react'
import { formatDistanceToNow } from 'date-fns'
import type { LucideIcon } from 'lucide-react'
import {
  Activity,
  AlertCircle,
  AppWindow,
  Cpu,
  HardDrive,
  HeartPulse,
  Layers,
  MemoryStick,
  Network,
  ScanLine,
  Shrink,
  Timer,
  Users,
  Zap,
} from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { useDatabaseMonitorChartFilters } from '@/hooks/use-database-monitor-chart-filters'
import type { MonitorResource } from '@/components/pages/projects/$projectId/usage/_components/UsageChartThreshold'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  formatCompactBytes,
  formatCompactCount,
} from '@/lib/usage/format-metric'
import {
  mapDedicatedDatabaseSpecifications,
  parseDatabaseMaxConnections,
} from '@/lib/database-specs'
import {
  MONGO_COLLECTION_ACTIVITY_LIMIT,
  MONGO_DATABASE_SPECS_SOURCE,
  useDatabaseSpecifications,
  useDedicatedDatabaseMonitorMetrics,
  useMongoCollectionActivity,
  useMongoDatabase,
  useMongoMetricsSampling,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import {
  formatMongoLatency,
  formatMongoUptime,
  MONGO_LONG_RUNNING_SECONDS,
  mongoCollectionDiskSize,
  rankMongoCollections,
  summarizeMongoConnections,
  summarizeMongoLatency,
  type MongoCollectionActivity,
} from '@/lib/mongo/metrics'
import {
  isMongoExecutionCommand,
  MONGO_OPERATIONS_AVAILABLE,
} from '@/lib/mongo/commands'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { useDebugMode } from '@/components/global/providers/DebugMode'
import {
  DEDICATED_DATABASE_COLD_STARTS_DESCRIPTION,
  DEDICATED_DATABASE_COMPUTE_DESCRIPTION,
  DEDICATED_DATABASE_CONNECTIONS_DESCRIPTION,
  DEDICATED_DATABASE_CPU_DESCRIPTION,
  DEDICATED_DATABASE_IOPS_DESCRIPTION,
  DEDICATED_DATABASE_MEMORY_DESCRIPTION,
  DEDICATED_DATABASE_NETWORK_DESCRIPTION,
  DEDICATED_DATABASE_STORAGE_DESCRIPTION,
  getDatabaseChartPoints,
  getDedicatedDatabaseGaugeHeadline,
  getDedicatedDatabaseRateHeadline,
  mergeDualUsageChartSeries,
  sumUsageChartPoints,
  usageChartPointsToMonitorSeries,
} from '@/lib/usage/dedicated-databases-usage'
import { shouldShowUsageChartSkeleton } from '@/lib/usage/usage-chart-loading'
import { localizeDigits } from '@/lib/i18n/currency'
import { getDateFnsLocale, getIntlLocale } from '@/lib/i18n/date-format'
import { DatabaseMonitorHeaderActions } from '../_components/DatabaseMonitorHeaderActions'
import { DatabaseMonitorNodeSelect } from '../_components/DatabaseMonitorNodeSelect'
import { DedicatedDatabaseDebugMetricsSection } from '../_components/DedicatedDatabaseDebugMetricsSection'
import { MysqlMetricChart } from '../mysql/_components/MysqlMetricChart'
import { MysqlMetricRankedList } from '../mysql/_components/MysqlMetricRankedList'
import { MysqlMetricKpiCard } from '../mysql/_components/MysqlMetricKpiCard'
import { MysqlMetricsBentoCard } from '../mysql/_components/MysqlMetricsBentoCard'
import { useT, type Translator } from '@/lib/i18n/translate'
import {
  getDatabaseMonitorEmptyMessage,
  resolveDatabaseCreatedAt,
} from '@/lib/databases/database-monitor-empty-state'

type MonitorNavItem = { id: string; label: string; icon: LucideIcon }
type MonitorNavGroup = { id: string; label: string; items: MonitorNavItem[] }

/** The shared chart cards anchor their sections with this id prefix. */
const SECTION_ID_PREFIX = 'mysql-metric-chart-'

const MONITOR_SCROLL_MARGIN =
  'scroll-mt-[calc(4rem+env(safe-area-inset-top))]' as const

/** Shown in a chart's frame while its series loads, instead of a skeleton. */
const CHART_LOADING_MESSAGE = 'Loading metrics...'

/** MongoDB counts operations (opcounters), not SQL queries. */
const MONGO_OPS_DESCRIPTION =
  'Operations per second handled by this database instance.'

function getUsageTone(
  percentage: number | null,
): 'normal' | 'warning' | 'critical' {
  if (percentage == null) return 'normal'
  if (percentage >= 90) return 'critical'
  if (percentage >= 75) return 'warning'
  return 'normal'
}

function monitorNavLinkClassName(isActive: boolean) {
  return cn(
    'flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-start text-[13px] font-medium transition-colors',
    isActive
      ? 'bg-accent text-foreground'
      : 'text-muted-foreground hover:bg-accent/50 hover:text-foreground',
  )
}

/** Whether the API runs `hello`, which gives the server's start. */
const SERVER_AVAILABLE = isMongoExecutionCommand('hello')

function MonitorSectionHeading({ title }: { title: string }) {
  return (
    <h2 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
      {title}
    </h2>
  )
}

function MongoMonitorNav({
  navGroups,
  activeSectionId,
  onNavigate,
}: {
  navGroups: MonitorNavGroup[]
  activeSectionId: string
  onNavigate: (id: string) => void
}) {
  const t = useT()
  return (
    <>
      <div className="space-y-2 lg:hidden" aria-label={t('Monitor metrics')}>
        <Select value={activeSectionId} onValueChange={onNavigate}>
          <SelectTrigger size="sm" className="h-9 w-full text-[13px]">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {navGroups.map((group) => (
              <SelectGroup key={group.id}>
                <SelectLabel className="text-[11px] uppercase tracking-wider">
                  {t(group.label)}
                </SelectLabel>
                {group.items.map((item) => {
                  const Icon = item.icon
                  return (
                    <SelectItem
                      key={item.id}
                      value={item.id}
                      className="text-[13px]"
                    >
                      <span className="flex items-center gap-2">
                        <Icon className="h-4 w-4 shrink-0" />
                        {t(item.label)}
                      </span>
                    </SelectItem>
                  )
                })}
              </SelectGroup>
            ))}
          </SelectContent>
        </Select>
      </div>

      <nav
        className="hidden w-[220px] shrink-0 flex-col gap-5 lg:sticky lg:top-4 lg:flex lg:self-start"
        aria-label={t('Monitor metrics')}
      >
        {navGroups.map((group) => (
          <div key={group.id}>
            <p className="px-3 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
              {t(group.label)}
            </p>
            <div className="flex flex-col gap-0.5">
              {group.items.map((item) => {
                const Icon = item.icon
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => onNavigate(item.id)}
                    className={monitorNavLinkClassName(
                      activeSectionId === item.id,
                    )}
                  >
                    <Icon className="h-4 w-4 shrink-0" />
                    <span className="truncate">{t(item.label)}</span>
                  </button>
                )
              })}
            </div>
          </div>
        ))}
      </nav>
    </>
  )
}

/** Time series report buckets, not documents, so they get no count. */
function collectionDetail(
  collection: MongoCollectionActivity,
  t: Translator,
): string | undefined {
  if (collection.type === 'timeseries') return t('Time series')
  if (collection.stats.count == null) return undefined
  return t('{count} documents').replace(
    '{count}',
    formatCompactCount(collection.stats.count),
  )
}

const ALL_NAV_GROUPS: MonitorNavGroup[] = [
  {
    id: 'overview',
    label: 'Overview',
    items: [{ id: 'health', label: 'Health', icon: HeartPulse }],
  },
  {
    id: 'compute',
    label: 'Compute',
    items: [
      { id: 'cpu', label: 'CPU', icon: Cpu },
      { id: 'memory', label: 'Memory', icon: MemoryStick },
      { id: 'qps', label: 'Operations per second', icon: Zap },
      { id: 'iops', label: 'Disk IOPS', icon: HardDrive },
      { id: 'network', label: 'Network', icon: Network },
    ],
  },
  {
    id: 'connections',
    label: 'Connections',
    items: [
      { id: 'connections', label: 'Connections', icon: Users },
      { id: 'connection-states', label: 'Connection states', icon: Activity },
      { id: 'connection-apps', label: 'Connections by app', icon: AppWindow },
      { id: 'session-signals', label: 'Session signals', icon: Timer },
    ],
  },
  {
    id: 'storage',
    label: 'Storage',
    items: [
      { id: 'storage', label: 'Storage', icon: HardDrive },
      { id: 'collections', label: 'Largest collections', icon: Layers },
      { id: 'reusable-space', label: 'Reusable space', icon: Shrink },
      { id: 'collection-scans', label: 'Collection scans', icon: ScanLine },
    ],
  },
]

/** Sections that read `$currentOp`, shown only where the API runs it. */
const OPERATION_SECTIONS = new Set([
  'connection-states',
  'connection-apps',
  'session-signals',
])

const NAV_GROUPS: MonitorNavGroup[] = MONGO_OPERATIONS_AVAILABLE
  ? ALL_NAV_GROUPS
  : ALL_NAV_GROUPS.map((group) => ({
      ...group,
      items: group.items.filter((item) => !OPERATION_SECTIONS.has(item.id)),
    }))

/** The write series the Disk IOPS chart draws beside reads. */
const IOPS_WRITE = ['dedicatedDatabases.iopsWrite'] as const

type MongoMonitorProps = {
  projectId: string
  databaseId: string
}

export function MongoMonitor({ projectId, databaseId }: MongoMonitorProps) {
  const t = useT()
  // Monitors on these charts watch the instance, read on its busiest node.
  const instance: MonitorResource = {
    type: 'dedicatedDatabase',
    id: databaseId,
  }
  const { project } = useProject(projectId)
  const { plan: organizationPlan } = useOrganizationPlan(project?.teamId)
  const {
    dateRange,
    chartInterval: resolvedInterval,
    dateRangePresetId,
    planChartIntervals,
    setDateRange,
    setChartInterval,
    refreshRollingDateRange,
    reset: resetMonitorFilters,
  } = useDatabaseMonitorChartFilters(organizationPlan)
  const [selectedOrdinal, setSelectedOrdinal] = useState(0)
  const [activeSectionId, setActiveSectionId] = useState('connections')

  useEffect(() => {
    resetMonitorFilters()
  }, [databaseId, resetMonitorFilters])

  const { database } = useMongoDatabase(projectId, databaseId)
  const { isDebugModeOpen } = useDebugMode()
  const replicaCount = database?.replicas ?? 0
  const metricsOrdinal = replicaCount > 0 ? selectedOrdinal : undefined
  const databaseCreatedAt = resolveDatabaseCreatedAt(database)
  const monitorChartEmptyMessage = useCallback(
    (isLoading: boolean, defaultMessage: string) =>
      isLoading
        ? CHART_LOADING_MESSAGE
        : getDatabaseMonitorEmptyMessage(databaseCreatedAt, defaultMessage),
    [databaseCreatedAt],
  )

  useEffect(() => {
    if (selectedOrdinal > replicaCount) {
      setSelectedOrdinal(0)
    }
  }, [replicaCount, selectedOrdinal])

  const { data: specificationsData } = useDatabaseSpecifications(
    projectId,
    MONGO_DATABASE_SPECS_SOURCE,
  )
  const specs = useMemo(
    () =>
      mapDedicatedDatabaseSpecifications(specificationsData?.specifications),
    [specificationsData?.specifications],
  )
  const currentSpec = useMemo(
    () => specs.find((spec) => spec.id === database?.specification),
    [specs, database?.specification],
  )

  const {
    operations,
    databaseStats,
    server,
    lastRecordedAt,
    isLoading: operationsLoading,
    isFetching,
    error,
    refresh,
  } = useMongoMetricsSampling(projectId, databaseId)

  const {
    activity,
    isLoading: activityLoading,
    isFetching: activityFetching,
    error: activityError,
    refetch: refetchActivity,
  } = useMongoCollectionActivity(projectId, databaseId)

  const dedicatedMetrics = useDedicatedDatabaseMonitorMetrics(
    projectId,
    databaseId,
    dateRange,
    true,
    resolvedInterval,
    metricsOrdinal,
    { includeDebugMetrics: isDebugModeOpen },
  )

  const storageLimitGb = useMemo(() => {
    if (database?.storage && database.storage > 0) {
      return database.storage
    }
    const rawSpec = specificationsData?.specifications?.find(
      (spec) => spec.slug === database?.specification,
    )
    if (rawSpec?.includedStorage && rawSpec.includedStorage > 0) {
      return rawSpec.includedStorage
    }
    return null
  }, [
    database?.specification,
    database?.storage,
    specificationsData?.specifications,
  ])

  const storageLimitBytes = useMemo(() => {
    if (storageLimitGb == null || storageLimitGb <= 0) return null
    return storageLimitGb * 1_000_000_000
  }, [storageLimitGb])

  const maxConnections = useMemo(
    () => parseDatabaseMaxConnections(currentSpec?.connections),
    [currentSpec?.connections],
  )

  const connections = useMemo(
    () => summarizeMongoConnections(operations),
    [operations],
  )
  const hasConnections = lastRecordedAt != null
  const dedicatedConnectionsPoints = getDatabaseChartPoints(
    dedicatedMetrics.connections,
  )
  // Without `$currentOp`, the latest sample of the connections metric.
  const connectionCount = MONGO_OPERATIONS_AVAILABLE
    ? hasConnections
      ? connections.total
      : null
    : (dedicatedConnectionsPoints.at(-1)?.total ?? null)

  const connectionUsagePercent = useMemo(() => {
    if (connectionCount == null || maxConnections == null) return null
    return (connectionCount / maxConnections) * 100
  }, [connectionCount, maxConnections])

  // dbStats: data files plus indexes, the space the database takes on disk.
  const storageUsedBytes = databaseStats
    ? databaseStats.storageSize + databaseStats.indexSize
    : null
  const storageUsagePercent = useMemo(() => {
    if (
      storageUsedBytes == null ||
      storageLimitBytes == null ||
      storageLimitBytes <= 0
    ) {
      return null
    }
    return (storageUsedBytes / storageLimitBytes) * 100
  }, [storageUsedBytes, storageLimitBytes])

  const scrollToChart = useCallback((id: string) => {
    setActiveSectionId(id)
    const el = document.getElementById(`${SECTION_ID_PREFIX}${id}`)
    el?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }, [])

  const collections = useMemo(() => activity?.collections ?? [], [activity])
  const latency = useMemo(
    () => (activity ? summarizeMongoLatency(collections) : null),
    [activity, collections],
  )

  const connectionStateBars = useMemo(
    () =>
      hasConnections
        ? [
            { label: t('Active'), value: connections.states.active },
            { label: t('Idle'), value: connections.states.idle },
            {
              label: t('Waiting for lock'),
              value: connections.states.waiting,
            },
          ].filter((state) => state.value > 0)
        : [],
    [connections.states, hasConnections, t],
  )

  const connectionAppBars = useMemo(
    () =>
      connections.apps.map((app) => ({
        label: app.source === 'unknown' ? t('Unknown') : app.label,
        value: app.count,
        detail: app.source === 'driver' ? t('no app name') : undefined,
      })),
    [connections.apps, t],
  )

  const collectionSizeBars = useMemo(
    () =>
      rankMongoCollections(collections, (collection) =>
        mongoCollectionDiskSize(collection.stats),
      ).map((collection) => ({
        label: collection.name,
        value: mongoCollectionDiskSize(collection.stats),
        detail: collectionDetail(collection, t),
      })),
    [collections, t],
  )

  const reusableSpaceBars = useMemo(
    () =>
      rankMongoCollections(
        collections,
        (collection) => collection.stats.freeStorageSize ?? 0,
      ).map((collection) => ({
        label: collection.name,
        value: collection.stats.freeStorageSize ?? 0,
        detail: t('{size} on disk').replace(
          '{size}',
          formatCompactBytes(collection.stats.storageSize ?? 0),
        ),
      })),
    [collections, t],
  )

  const collectionScanBars = useMemo(
    () =>
      rankMongoCollections(
        collections,
        (collection) => collection.stats.collectionScans ?? 0,
      ).map((collection) => ({
        label: collection.name,
        value: collection.stats.collectionScans ?? 0,
        detail: collectionDetail(collection, t),
      })),
    [collections, t],
  )

  /** Read only part of the database: say so under each collection ranking. */
  const collectionsNote = activity?.truncated
    ? ` ${t('Based on the first {count} collections.').replace('{count}', String(MONGO_COLLECTION_ACTIVITY_LIMIT))}`
    : ''

  const cpuPoints = getDatabaseChartPoints(dedicatedMetrics.cpu)
  const memoryPoints = getDatabaseChartPoints(dedicatedMetrics.memory)
  const qpsPoints = getDatabaseChartPoints(dedicatedMetrics.qps)
  const iopsReadPoints = getDatabaseChartPoints(dedicatedMetrics.iopsRead)
  const iopsWritePoints = getDatabaseChartPoints(dedicatedMetrics.iopsWrite)
  const dedicatedStoragePoints = getDatabaseChartPoints(
    dedicatedMetrics.storage,
  )
  const networkInboundPoints = getDatabaseChartPoints(
    dedicatedMetrics.networkInbound,
  )
  const networkOutboundPoints = getDatabaseChartPoints(
    dedicatedMetrics.networkOutbound,
  )
  const networkComputePoints = getDatabaseChartPoints(
    dedicatedMetrics.networkCompute,
  )
  const coldStartsPoints = getDatabaseChartPoints(dedicatedMetrics.coldStarts)

  const cpuSeries = useMemo(
    () => usageChartPointsToMonitorSeries(cpuPoints),
    [cpuPoints],
  )
  const memorySeries = useMemo(
    () => usageChartPointsToMonitorSeries(memoryPoints),
    [memoryPoints],
  )
  const qpsSeries = useMemo(
    () => usageChartPointsToMonitorSeries(qpsPoints),
    [qpsPoints],
  )
  const iopsSeries = useMemo(
    () => mergeDualUsageChartSeries(iopsReadPoints, iopsWritePoints),
    [iopsReadPoints, iopsWritePoints],
  )
  const networkSeries = useMemo(
    () =>
      mergeDualUsageChartSeries(networkInboundPoints, networkOutboundPoints),
    [networkInboundPoints, networkOutboundPoints],
  )
  const dedicatedStorageSeries = useMemo(
    () => usageChartPointsToMonitorSeries(dedicatedStoragePoints),
    [dedicatedStoragePoints],
  )
  const dedicatedConnectionsSeries = useMemo(
    () => usageChartPointsToMonitorSeries(dedicatedConnectionsPoints),
    [dedicatedConnectionsPoints],
  )
  const networkComputeSeries = useMemo(
    () => usageChartPointsToMonitorSeries(networkComputePoints),
    [networkComputePoints],
  )
  const coldStartsSeries = useMemo(
    () => usageChartPointsToMonitorSeries(coldStartsPoints),
    [coldStartsPoints],
  )

  const cpuPercent = getDedicatedDatabaseGaugeHeadline(cpuPoints)
  const memoryPercent = getDedicatedDatabaseGaugeHeadline(memoryPoints)
  const qpsLatest = getDedicatedDatabaseRateHeadline(qpsPoints)
  const iopsReadLatest = getDedicatedDatabaseRateHeadline(iopsReadPoints)
  const iopsWriteLatest = getDedicatedDatabaseRateHeadline(iopsWritePoints)
  const networkInboundTotal = sumUsageChartPoints(networkInboundPoints)
  const networkOutboundTotal = sumUsageChartPoints(networkOutboundPoints)
  const networkComputeTotal = sumUsageChartPoints(networkComputePoints)
  const coldStartsTotal = sumUsageChartPoints(coldStartsPoints)

  // The charts show their frame with a message while they load, not bars.
  const cpuChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.cpu.isError,
    dedicatedMetrics.cpu.isLoading,
    dedicatedMetrics.cpu.isPlaceholderData,
  )
  const memoryChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.memory.isError,
    dedicatedMetrics.memory.isLoading,
    dedicatedMetrics.memory.isPlaceholderData,
  )
  const qpsChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.qps.isError,
    dedicatedMetrics.qps.isLoading,
    dedicatedMetrics.qps.isPlaceholderData,
  )
  const iopsChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.iopsRead.isError || dedicatedMetrics.iopsWrite.isError,
    dedicatedMetrics.iopsRead.isLoading || dedicatedMetrics.iopsWrite.isLoading,
    dedicatedMetrics.iopsRead.isPlaceholderData ||
      dedicatedMetrics.iopsWrite.isPlaceholderData,
  )
  const connectionsChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.connections.isError,
    dedicatedMetrics.connections.isLoading,
    dedicatedMetrics.connections.isPlaceholderData,
  )
  const storageChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.storage.isError,
    dedicatedMetrics.storage.isLoading,
    dedicatedMetrics.storage.isPlaceholderData,
  )
  const networkChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.networkInbound.isError ||
      dedicatedMetrics.networkOutbound.isError,
    dedicatedMetrics.networkInbound.isLoading ||
      dedicatedMetrics.networkOutbound.isLoading,
    dedicatedMetrics.networkInbound.isPlaceholderData ||
      dedicatedMetrics.networkOutbound.isPlaceholderData,
  )
  const networkComputeChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.networkCompute.isError,
    dedicatedMetrics.networkCompute.isLoading,
    dedicatedMetrics.networkCompute.isPlaceholderData,
  )
  const coldStartsChartLoading = shouldShowUsageChartSkeleton(
    dedicatedMetrics.coldStarts.isError,
    dedicatedMetrics.coldStarts.isLoading,
    dedicatedMetrics.coldStarts.isPlaceholderData,
  )

  const refetchDedicatedMetrics = dedicatedMetrics.refetchAll
  const handleRefresh = useCallback(async () => {
    refreshRollingDateRange()
    await Promise.all([refresh(), refetchActivity(), refetchDedicatedMetrics()])
  }, [
    refetchActivity,
    refetchDedicatedMetrics,
    refresh,
    refreshRollingDateRange,
  ])

  const metricsError = error ?? activityError ?? null

  return (
    <div className="flex h-full min-h-0 w-full flex-col overflow-hidden">
      <div className="shrink-0 border-b border-border bg-background px-4 py-3 sm:px-6">
        <div className="flex w-full flex-wrap items-center gap-3">
          <DatabaseMonitorNodeSelect
            replicaCount={replicaCount}
            value={selectedOrdinal}
            onValueChange={setSelectedOrdinal}
            className="h-9"
          />
          {lastRecordedAt ? (
            <span className="text-[12px] text-muted-foreground">
              {t('Updated {time}').replace(
                '{time}',
                formatDistanceToNow(lastRecordedAt, {
                  addSuffix: true,
                  locale: getDateFnsLocale(),
                }),
              )}
            </span>
          ) : null}
          <div className="ms-auto flex shrink-0 flex-wrap items-center justify-end gap-3">
            <DatabaseMonitorHeaderActions
              dateRange={dateRange}
              dateRangePresetId={dateRangePresetId}
              onDateRangeChange={setDateRange}
              chartInterval={resolvedInterval}
              onChartIntervalChange={setChartInterval}
              allowedIntervals={planChartIntervals}
              onRefresh={() => void handleRefresh()}
              isRefreshing={
                isFetching ||
                activityFetching ||
                dedicatedMetrics.cpu.isFetching ||
                dedicatedMetrics.memory.isFetching
              }
            />
          </div>
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="w-full px-4 py-4 sm:px-6 sm:py-6">
          {metricsError ? (
            <Alert variant="destructive" className="mb-6">
              <AlertCircle className="h-4 w-4" />
              <AlertTitle>{t('Failed to load metrics')}</AlertTitle>
              <AlertDescription className="text-[13px]">
                {getErrorMessage(metricsError)}
              </AlertDescription>
            </Alert>
          ) : null}

          <div className="flex flex-col gap-4 lg:flex-row lg:gap-10">
            <MongoMonitorNav
              navGroups={NAV_GROUPS}
              activeSectionId={activeSectionId}
              onNavigate={scrollToChart}
            />

            <div className="min-w-0 flex-1 space-y-10">
              <section className="space-y-6">
                <MonitorSectionHeading title={t('Overview')} />

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                  <MysqlMetricKpiCard
                    label={t('Connections')}
                    value={
                      connectionCount != null ? String(connectionCount) : '-'
                    }
                    subValue={
                      maxConnections != null ? `/ ${maxConnections}` : undefined
                    }
                    description={
                      MONGO_OPERATIONS_AVAILABLE
                        ? t(
                            'Client connections open to this database, not counting the Console.',
                          )
                        : t(
                            'Connections open to this database at the latest metrics sample.',
                          )
                    }
                    progress={connectionUsagePercent}
                    progressTone={getUsageTone(connectionUsagePercent)}
                  />
                  <MysqlMetricKpiCard
                    label={t('Storage used')}
                    value={
                      storageUsedBytes != null
                        ? formatCompactBytes(storageUsedBytes)
                        : '-'
                    }
                    description={t(
                      'Data and indexes this database stores on disk, from the storage stats of its collections, compared to provisioned capacity.',
                    )}
                    progress={storageUsagePercent}
                    progressTone={getUsageTone(storageUsagePercent)}
                    progressCaption={
                      storageUsedBytes != null && storageLimitBytes != null
                        ? `${t('{used} of {limit} available')
                            .replace(
                              '{used}',
                              formatCompactBytes(storageUsedBytes),
                            )
                            .replace(
                              '{limit}',
                              formatCompactBytes(storageLimitBytes),
                            )}${
                            storageUsagePercent != null
                              ? ` (${localizeDigits(storageUsagePercent.toFixed(1))}%)`
                              : ''
                          }`
                        : undefined
                    }
                  />
                  <MysqlMetricKpiCard
                    label={t('Documents')}
                    value={
                      databaseStats
                        ? formatCompactCount(databaseStats.objects)
                        : '-'
                    }
                    subValue={
                      databaseStats && databaseStats.objects > 0
                        ? t('{size} average size').replace(
                            '{size}',
                            formatCompactBytes(databaseStats.avgObjSize),
                          )
                        : undefined
                    }
                    description={t(
                      'Documents stored in this database and their average size, from the storage stats of its collections. Time series collections count their buckets, not their measurements.',
                    )}
                  />
                </div>

                <div
                  id={`${SECTION_ID_PREFIX}health`}
                  className={MONITOR_SCROLL_MARGIN}
                >
                  <MysqlMetricsBentoCard
                    title={t('Health')}
                    columns={SERVER_AVAILABLE ? 4 : 2}
                    tiles={[
                      ...(SERVER_AVAILABLE
                        ? [
                            {
                              id: 'server-uptime',
                              label: t('Server uptime'),
                              value: server
                                ? formatMongoUptime(server.uptimeSeconds)
                                : '-',
                              description: t(
                                'Time elapsed since the MongoDB server process last started.',
                              ),
                            },
                            {
                              id: 'server-started',
                              label: t('Server started'),
                              value: server?.startedAt ? (
                                <DateTooltip
                                  date={new Date(server.startedAt)}
                                />
                              ) : (
                                '-'
                              ),
                              description: t(
                                'When the MongoDB server process was last started.',
                              ),
                            },
                          ]
                        : []),
                      {
                        id: 'reads',
                        label: t('Reads'),
                        value: latency
                          ? formatCompactCount(latency.reads.ops)
                          : '-',
                        subValue:
                          latency?.reads.averageMicros != null
                            ? t('{latency} average').replace(
                                '{latency}',
                                formatMongoLatency(latency.reads.averageMicros),
                              )
                            : latency
                              ? t('since server start')
                              : undefined,
                        description: t(
                          "Reads on this database's collections since the server started, and their average latency.",
                        ),
                      },
                      {
                        id: 'writes',
                        label: t('Writes'),
                        value: latency
                          ? formatCompactCount(latency.writes.ops)
                          : '-',
                        subValue:
                          latency?.writes.averageMicros != null
                            ? t('{latency} average').replace(
                                '{latency}',
                                formatMongoLatency(
                                  latency.writes.averageMicros,
                                ),
                              )
                            : latency
                              ? t('since server start')
                              : undefined,
                        description: t(
                          "Inserts, updates and deletes on this database's collections since the server started, and their average latency.",
                        ),
                      },
                    ]}
                  />
                </div>
              </section>

              <section className="space-y-6">
                <MonitorSectionHeading title={t('Compute')} />

                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                  <MysqlMetricKpiCard
                    label={t('CPU')}
                    value={
                      cpuPoints.length > 0 ? `${localizeDigits(cpuPercent.toFixed(1))}%` : '-'
                    }
                    description={t(DEDICATED_DATABASE_CPU_DESCRIPTION)}
                    progress={cpuPoints.length > 0 ? cpuPercent : null}
                    progressTone={getUsageTone(
                      cpuPoints.length > 0 ? cpuPercent : null,
                    )}
                  />
                  <MysqlMetricKpiCard
                    label={t('Memory')}
                    value={
                      memoryPoints.length > 0
                        ? `${localizeDigits(memoryPercent.toFixed(1))}%`
                        : '-'
                    }
                    description={t(DEDICATED_DATABASE_MEMORY_DESCRIPTION)}
                    progress={memoryPoints.length > 0 ? memoryPercent : null}
                    progressTone={getUsageTone(
                      memoryPoints.length > 0 ? memoryPercent : null,
                    )}
                  />
                  <MysqlMetricKpiCard
                    label={t('Operations per second')}
                    value={qpsPoints.length > 0 ? localizeDigits(qpsLatest.toFixed(1)) : '-'}
                    description={t(MONGO_OPS_DESCRIPTION)}
                  />
                  <MysqlMetricKpiCard
                    label={t('Disk IOPS')}
                    value={
                      iopsChartLoading &&
                      iopsReadPoints.length === 0 &&
                      iopsWritePoints.length === 0
                        ? '-'
                        : `${localizeDigits((iopsReadPoints.length > 0 ? iopsReadLatest : 0).toFixed(1))} ${t('read')} · ${localizeDigits((iopsWritePoints.length > 0 ? iopsWriteLatest : 0).toFixed(1))} ${t('write')}`
                    }
                    description={t(DEDICATED_DATABASE_IOPS_DESCRIPTION)}
                  />
                  <MysqlMetricKpiCard
                    label={t('Network')}
                    value={
                      networkChartLoading &&
                      networkInboundPoints.length === 0 &&
                      networkOutboundPoints.length === 0
                        ? '-'
                        : formatCompactBytes(networkInboundTotal)
                    }
                    subValue={
                      networkOutboundPoints.length > 0
                        ? `${formatCompactBytes(networkOutboundTotal)} ${t('outbound')}`
                        : undefined
                    }
                    description={t(DEDICATED_DATABASE_NETWORK_DESCRIPTION)}
                  />
                </div>

                <div className="space-y-6">
                  <MysqlMetricChart
                    id="cpu"
                    monitorMetric="dedicatedDatabases.cpu"
                    monitorResource={instance}
                    title={t('CPU')}
                    description={t(DEDICATED_DATABASE_CPU_DESCRIPTION)}
                    unit=""
                    data={cpuSeries}
                    formatY={(value) => `${localizeDigits(value.toFixed(1))}%`}
                    usageValue={cpuPoints.length > 0 ? cpuPercent : null}
                    usageQuota={100}
                    usageUnitLabel="utilization"
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      cpuChartLoading,
                      'No CPU metrics for this date range',
                    )}
                  />

                  <MysqlMetricChart
                    id="memory"
                    monitorMetric="dedicatedDatabases.memory"
                    monitorResource={instance}
                    title={t('Memory')}
                    description={t(DEDICATED_DATABASE_MEMORY_DESCRIPTION)}
                    unit=""
                    data={memorySeries}
                    formatY={(value) => `${localizeDigits(value.toFixed(1))}%`}
                    usageValue={memoryPoints.length > 0 ? memoryPercent : null}
                    usageQuota={100}
                    usageUnitLabel="utilization"
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      memoryChartLoading,
                      'No memory metrics for this date range',
                    )}
                  />

                  <MysqlMetricChart
                    id="qps"
                    monitorMetric="dedicatedDatabases.qps"
                    monitorResource={instance}
                    title={t('Operations per second')}
                    description={t(MONGO_OPS_DESCRIPTION)}
                    unit="ops/s"
                    data={qpsSeries}
                    formatY={(value) => localizeDigits(value.toFixed(1))}
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      qpsChartLoading,
                      'No operation metrics for this date range',
                    )}
                  />

                  <MysqlMetricChart
                    id="iops"
                    monitorMetric="dedicatedDatabases.iopsRead"
                    monitorAlternatives={IOPS_WRITE}
                    monitorResource={instance}
                    title={t('Disk IOPS')}
                    description={t(DEDICATED_DATABASE_IOPS_DESCRIPTION)}
                    unit="iops"
                    primaryLabel="Reads"
                    secondaryLabel="Writes"
                    secondaryUnit="iops"
                    data={iopsSeries}
                    formatY={(value) => localizeDigits(value.toFixed(1))}
                    formatSecondaryY={(value) => localizeDigits(value.toFixed(1))}
                    usageValue={
                      iopsReadPoints.length > 0 || iopsWritePoints.length > 0
                        ? iopsReadPoints.length > 0
                          ? iopsReadLatest
                          : 0
                        : null
                    }
                    usageSecondaryValue={
                      iopsReadPoints.length > 0 || iopsWritePoints.length > 0
                        ? iopsWritePoints.length > 0
                          ? iopsWriteLatest
                          : 0
                        : null
                    }
                    usageUnitLabel="read"
                    usageSecondaryUnitLabel="write"
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      iopsChartLoading,
                      'No IOPS metrics for this date range',
                    )}
                  />

                  <MysqlMetricChart
                    id="network"
                    title={t('Network')}
                    description={t(DEDICATED_DATABASE_NETWORK_DESCRIPTION)}
                    unit=""
                    primaryLabel="Inbound"
                    secondaryLabel="Outbound"
                    data={networkSeries}
                    formatY={(value) => formatCompactBytes(value)}
                    formatSecondaryY={(value) => formatCompactBytes(value)}
                    usageValue={
                      networkInboundPoints.length > 0 ||
                      networkOutboundPoints.length > 0
                        ? networkInboundTotal
                        : null
                    }
                    usageSecondaryValue={
                      networkInboundPoints.length > 0 ||
                      networkOutboundPoints.length > 0
                        ? networkOutboundTotal
                        : null
                    }
                    usageUnitLabel="inbound"
                    usageSecondaryUnitLabel="outbound"
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      networkChartLoading,
                      'No network metrics for this date range',
                    )}
                  />
                </div>
              </section>

              <section className="space-y-6">
                <MonitorSectionHeading title={t('Connections')} />

                <div className="space-y-6">
                  <MysqlMetricChart
                    id="connections"
                    monitorMetric="dedicatedDatabases.connections"
                    monitorResource={instance}
                    title={t('Connections')}
                    description={t(DEDICATED_DATABASE_CONNECTIONS_DESCRIPTION)}
                    unit="connections"
                    data={dedicatedConnectionsSeries}
                    formatY={(value) => Math.round(value).toLocaleString(getIntlLocale())}
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      connectionsChartLoading,
                      'No connection metrics for this date range',
                    )}
                  />

                  {MONGO_OPERATIONS_AVAILABLE ? (
                    <>
                      <MysqlMetricRankedList
                        id="connection-states"
                        title={t('Connection states')}
                        description={t(
                          'Client connections by state, from $currentOp. Connections the Console opens are left out.',
                        )}
                        items={connectionStateBars}
                        formatValue={(value) =>
                          Math.round(value).toLocaleString(getIntlLocale())
                        }
                        emptyMessage={
                          operationsLoading
                            ? t('Loading connection states...')
                            : t('No client connections.')
                        }
                      />

                      <MysqlMetricRankedList
                        id="connection-apps"
                        title={t('Connections by app')}
                        description={t(
                          'Client connections grouped by the app name their driver sends, or by driver when there is none.',
                        )}
                        items={connectionAppBars}
                        formatValue={(value) =>
                          Math.round(value).toLocaleString(getIntlLocale())
                        }
                        emptyMessage={
                          operationsLoading
                            ? t('Loading connection apps...')
                            : t('No client connections.')
                        }
                      />

                      <div
                        id={`${SECTION_ID_PREFIX}session-signals`}
                        className={MONITOR_SCROLL_MARGIN}
                      >
                        <MysqlMetricsBentoCard
                          title={t('Session signals')}
                          tiles={[
                            {
                              id: 'long-running',
                              label: t('Long-running operations'),
                              value: hasConnections
                                ? String(connections.longRunning)
                                : '-',
                              subValue: t('active over {seconds}s').replace(
                                '{seconds}',
                                String(MONGO_LONG_RUNNING_SECONDS),
                              ),
                              description: t(
                                'Operations from client connections that have been running for more than {seconds} seconds.',
                              ).replace(
                                '{seconds}',
                                String(MONGO_LONG_RUNNING_SECONDS),
                              ),
                            },
                            {
                              id: 'waiting-for-lock',
                              label: t('Waiting for lock'),
                              value: hasConnections
                                ? String(connections.states.waiting)
                                : '-',
                              description: t(
                                'Operations blocked until another operation releases a lock, such as an index build or a collection drop.',
                              ),
                            },
                          ]}
                        />
                      </div>
                    </>
                  ) : null}
                </div>
              </section>

              <section className="space-y-6">
                <MonitorSectionHeading title={t('Storage')} />

                <div className="space-y-6">
                  <MysqlMetricChart
                    id="storage"
                    monitorMetric="dedicatedDatabases.storage"
                    monitorResource={instance}
                    title={t('Storage')}
                    description={t(DEDICATED_DATABASE_STORAGE_DESCRIPTION)}
                    unit=""
                    data={dedicatedStorageSeries}
                    formatY={(value) => formatCompactBytes(value)}
                    usageValue={
                      dedicatedStoragePoints.length > 0
                        ? getDedicatedDatabaseGaugeHeadline(
                            dedicatedStoragePoints,
                          )
                        : null
                    }
                    usageQuota={storageLimitBytes}
                    isLoading={false}
                    chartInterval={resolvedInterval}
                    onDateRangeChange={setDateRange}
                    emptyMessage={monitorChartEmptyMessage(
                      storageChartLoading,
                      'No storage metrics for this date range',
                    )}
                  />

                  <MysqlMetricRankedList
                    id="collections"
                    title={t('Largest collections')}
                    description={`${t('Top collections by size on disk, data and indexes together, from $collStats.')}${collectionsNote}`}
                    items={collectionSizeBars}
                    emptyMessage={
                      activityLoading
                        ? t('Loading collection stats...')
                        : t('No collections in this database yet.')
                    }
                  />

                  <MysqlMetricRankedList
                    id="reusable-space"
                    title={t('Reusable space')}
                    description={`${t('Space freed inside each collection by deletes and updates. New writes reuse it; run compact on a collection to return it to the disk.')}${collectionsNote}`}
                    items={reusableSpaceBars}
                    emptyMessage={
                      activityLoading
                        ? t('Loading collection stats...')
                        : t('No reusable space in this database.')
                    }
                  />

                  <MysqlMetricRankedList
                    id="collection-scans"
                    title={t('Collection scans')}
                    description={`${t('Queries that read every document of a collection since the server started. Many scans on a large collection usually mean a missing index.')}${collectionsNote}`}
                    items={collectionScanBars}
                    formatValue={(value) => formatCompactCount(value)}
                    emptyMessage={
                      activityLoading
                        ? t('Loading collection stats...')
                        : t('No collection scans since the server started.')
                    }
                  />
                </div>
              </section>

              <DedicatedDatabaseDebugMetricsSection>
                <MysqlMetricChart
                  id="network-compute"
                  title={t('Compute')}
                  description={t(DEDICATED_DATABASE_COMPUTE_DESCRIPTION)}
                  unit=""
                  data={networkComputeSeries}
                  formatY={(value) => formatCompactBytes(value)}
                  usageValue={
                    networkComputePoints.length > 0 ? networkComputeTotal : null
                  }
                  usageUnitLabel="total"
                  isLoading={false}
                  chartInterval={resolvedInterval}
                  onDateRangeChange={setDateRange}
                  emptyMessage={monitorChartEmptyMessage(
                    networkComputeChartLoading,
                    'No compute metrics for this date range',
                  )}
                  className="border-purple-500/20"
                />

                <MysqlMetricChart
                  id="cold-starts"
                  title={t('Cold starts')}
                  description={t(DEDICATED_DATABASE_COLD_STARTS_DESCRIPTION)}
                  unit="starts"
                  data={coldStartsSeries}
                  formatY={(value) => Math.round(value).toLocaleString(getIntlLocale())}
                  usageValue={
                    coldStartsPoints.length > 0 ? coldStartsTotal : null
                  }
                  usageUnitLabel="total"
                  isLoading={false}
                  chartInterval={resolvedInterval}
                  onDateRangeChange={setDateRange}
                  emptyMessage={monitorChartEmptyMessage(
                    coldStartsChartLoading,
                    'No cold start metrics for this date range',
                  )}
                  className="border-purple-500/20"
                />
              </DedicatedDatabaseDebugMetricsSection>
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}
