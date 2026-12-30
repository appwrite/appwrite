import { useCallback, useEffect, useMemo, useState } from 'react'
import { endOfDay, startOfDay, subDays } from 'date-fns'
import type { DateRange } from 'react-day-picker'
import { AlertTriangle, Info, Minus, Plus, X } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Switch } from '@/components/ui/switch'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { formatCurrency } from '@/components/pages/organizations/$orgId/billing/utils'
import { ContactSalesLink } from '@/components/global/shared/ContactSalesLink'
import {
  MAX_DEDICATED_DB_PITR_RETENTION_DAYS,
  MIN_DEDICATED_DB_PITR_RETENTION_DAYS,
} from '@/lib/databases/dedicated-database-safeguards'
import {
  calculateDedicatedDatabaseMonthlyCost,
  getDedicatedDatabaseCreatePricing,
  getSpecificationCurrency,
  MAX_DEDICATED_DB_HA_REPLICA_COUNT,
} from '@/lib/database-create-pricing'
import {
  mapDedicatedDatabaseSpecifications,
  parseDatabaseMaxConnections,
} from '@/lib/database-specs'
import {
  MONGO_DATABASE_SPECS_SOURCE,
  useDatabaseSpecifications,
  useDedicatedDatabaseCardMetrics,
  useDedicatedDatabaseStorageChart,
  useMongoDatabaseReplicas,
  useOrganizationPlan,
  useProject,
  useUpdateMongoDatabase,
  useUpdateMongoDatabaseReplication,
} from '@/lib/react-query/hooks'
import { isDedicatedDatabaseReady } from '@/lib/databases/dedicated-database-status'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import { getDedicatedDatabaseGaugeHeadline } from '@/lib/usage/dedicated-databases-usage'
import { formatCompactBytes } from '@/lib/usage/format-metric'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import { localizeDigits } from '@/lib/i18n/currency'
import { useT } from '@/lib/i18n/translate'
import {
  DatabaseClusterPreview,
  clusterNodeStatusesFromMembers,
  clusterReplicaChangePreview,
  resolveClusterProxyLabel,
} from '../../../_components/DatabaseClusterPreview'
import { DisabledReason } from './DisabledReason'
import {
  MongoWriteConcernPicker,
  mongoWriteConcernLabel,
} from './MongoWriteConcernPicker'
import {
  isWholeNumberInRange,
  rangeReason,
  updateDisabledReason,
  useMongoSettingsWriteAccess,
  type MongoDatabaseSettingsCardProps,
} from './mongo-database-settings-card'

/**
 * Replica set sizes offered self-serve, as secondaries on top of the primary.
 * Every member votes and can be elected, so odd member counts keep a voting
 * majority through failures.
 */
const MONGO_SECONDARY_OPTIONS = [
  {
    count: 0,
    label: 'None',
    description:
      'Primary only. Suitable for development and workloads that can tolerate brief downtime.',
  },
  {
    count: 1,
    label: '1 secondary',
    description:
      'Keeps a live copy of your data. A two-member replica set cannot elect a new primary on its own, so add another secondary for automatic failover.',
  },
  {
    count: 2,
    label: '2 secondaries',
    description:
      'A three-member replica set keeps a voting majority and elects a new primary when one member fails.',
  },
  {
    count: 3,
    label: '3 secondaries',
    description:
      'A four-member replica set for extra copies of your data. Electing a primary needs three members.',
  },
  {
    count: 4,
    label: '4 secondaries',
    description:
      'A five-member replica set keeps a voting majority when two members fail.',
  },
  {
    count: 5,
    label: '5 secondaries',
    description:
      'A six-member replica set, the largest self-serve configuration. Electing a primary needs four members.',
  },
] as const

/** Sync modes that wait on a secondary, so a primary-only set cannot use them. */
const WRITE_CONCERNS_NEEDING_SECONDARIES = ['sync', 'quorum'] as const

/** The API's accepted ranges for the numeric settings below. */
const IDLE_TIMEOUT_SECONDS_RANGE = { min: 60, max: 86400 }
const AUTOSCALING_THRESHOLD_RANGE = { min: 50, max: 95 }
/** Cloud's default `maxStorageGb`; 0 means no limit. */
const AUTOSCALING_MAX_GB_RANGE = { min: 0, max: 16384 }

function getSecondaryOption(count: number) {
  return (
    MONGO_SECONDARY_OPTIONS.find((option) => option.count === count) ??
    MONGO_SECONDARY_OPTIONS[0]
  )
}

function getDefaultStorageUsageDateRange(): DateRange {
  return {
    from: startOfDay(subDays(new Date(), 1)),
    to: endOfDay(new Date()),
  }
}

function getStorageUsageTone(
  percentage: number | null,
): 'normal' | 'warning' | 'critical' {
  if (percentage == null) return 'normal'
  if (percentage >= 90) return 'critical'
  if (percentage >= 75) return 'warning'
  return 'normal'
}

export function MongoDatabaseReplicaSetCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const updateMutation = useUpdateMongoDatabaseReplication(
    projectId,
    databaseId,
  )
  const { data: specificationsData } = useDatabaseSpecifications(
    projectId,
    MONGO_DATABASE_SPECS_SOURCE,
  )
  const [replicaCount, setReplicaCount] = useState(database.replicas ?? 0)
  const committedReplicaCount = database.replicas ?? 0
  const fetchReplicas =
    committedReplicaCount > 0 || replicaCount > 0 || updateMutation.isPending
  const { members, refetch: refetchReplicas } = useMongoDatabaseReplicas(
    projectId,
    databaseId,
    fetchReplicas,
  )
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  useEffect(() => {
    setReplicaCount(database.replicas ?? 0)
  }, [database.replicas])

  const secondaryOption = useMemo(
    () => getSecondaryOption(replicaCount),
    [replicaCount],
  )

  const maxConnections = useMemo(() => {
    const specs = mapDedicatedDatabaseSpecifications(
      specificationsData?.specifications,
    )
    const currentSpec = specs.find((spec) => spec.id === database.specification)
    return parseDatabaseMaxConnections(currentSpec?.connections)
  }, [database.specification, specificationsData?.specifications])

  const memberSecondaryCount = useMemo(
    () =>
      members.filter(
        (member) =>
          String(member.role ?? '')
            .trim()
            .toLowerCase() !== 'primary',
      ).length,
    [members],
  )

  // Keep still-present members in the diagram while a removal catches up, and
  // while the draft count is below the live replica set before Update.
  const presentReplicaCount = Math.max(
    committedReplicaCount,
    memberSecondaryCount,
  )

  const [topologyRefreshing, setTopologyRefreshing] = useState(false)

  const {
    nodeMetrics,
    connections,
    isLoading: metricsLoading,
    refetch: refetchMetrics,
  } = useDedicatedDatabaseCardMetrics(
    projectId,
    databaseId,
    presentReplicaCount,
    features.usageStats,
  )

  const handleTopologyRefresh = useCallback(() => {
    setTopologyRefreshing(true)
    void Promise.all([refetchReplicas(), refetchMetrics()]).finally(() => {
      setTopologyRefreshing(false)
    })
  }, [refetchMetrics, refetchReplicas])

  const memberStatuses = useMemo(
    () =>
      clusterNodeStatusesFromMembers(
        members,
        presentReplicaCount,
        isDedicatedDatabaseReady(database.status) ? 'active' : database.status,
      ),
    [database.status, members, presentReplicaCount],
  )

  // The endpoint is a proxy that routes every connection to the current primary.
  const clusterProxy = useMemo(
    () => ({
      label: resolveClusterProxyLabel({
        engine: database.engine || 'mongodb',
        api: database.api,
        t,
      }),
      connections: {
        current: metricsLoading ? null : connections,
        max: maxConnections,
      },
      status: memberStatuses[0] ?? 'active',
    }),
    [
      connections,
      database.api,
      database.engine,
      maxConnections,
      memberStatuses,
      metricsLoading,
      t,
    ],
  )

  const replicasDirty = replicaCount !== committedReplicaCount
  const clusterPreview = useMemo(
    () =>
      clusterReplicaChangePreview(
        database.status,
        presentReplicaCount,
        replicaCount,
        memberStatuses,
      ),
    [database.status, memberStatuses, presentReplicaCount, replicaCount],
  )
  const resetsWriteConcern =
    replicasDirty &&
    replicaCount === 0 &&
    (database.syncMode || 'async') !== 'async'

  const handleReplicasUpdate = () => {
    updateMutation.mutate(
      { replicas: replicaCount },
      {
        onSuccess: () => toast.success(t('Replica set updated')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update the replica set')),
          ),
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Replica set')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'Add secondaries to the replica set. Each secondary copies writes from the primary, and one is elected primary if the primary fails while a voting majority of members remains. Your connection string stays the same.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-6">
        <div className="flex items-start justify-between gap-6">
          <div className="min-w-0 flex-1 space-y-2">
            <div className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
              <Label className="text-[13px] font-medium text-foreground">
                {t('Secondaries')}
              </Label>
              <span className="text-[12px] text-muted-foreground">
                {t(secondaryOption.label)} · 0–
                {MAX_DEDICATED_DB_HA_REPLICA_COUNT}
              </span>
            </div>
            <p className="text-[13px] leading-relaxed text-muted-foreground">
              {t(secondaryOption.description)}
            </p>
          </div>
          <DisabledReason reason={writeTooltip}>
            <div
              className="flex shrink-0 items-center gap-1.5"
              role="group"
              aria-label={t('Secondaries')}
            >
              <Button
                type="button"
                variant="outline"
                size="icon"
                className="size-8"
                aria-label={t('Remove a secondary')}
                disabled={writeDisabled || replicaCount <= 0}
                onClick={() =>
                  setReplicaCount((count) => Math.max(0, count - 1))
                }
              >
                <Minus className="size-3.5" />
              </Button>
              <span className="flex size-8 items-center justify-center rounded-md border border-border bg-muted/40 text-[13px] font-semibold tabular-nums text-foreground">
                {replicaCount}
              </span>
              <Button
                type="button"
                variant="outline"
                size="icon"
                className="size-8"
                aria-label={t('Add a secondary')}
                disabled={
                  writeDisabled ||
                  replicaCount >= MAX_DEDICATED_DB_HA_REPLICA_COUNT
                }
                onClick={() =>
                  setReplicaCount((count) =>
                    Math.min(MAX_DEDICATED_DB_HA_REPLICA_COUNT, count + 1),
                  )
                }
              >
                <Plus className="size-3.5" />
              </Button>
            </div>
          </DisabledReason>
        </div>

        {resetsWriteConcern ? (
          <Alert>
            <Info className="h-4 w-4" />
            <AlertDescription className="text-[12px]">
              {t(
                'Removing every secondary also resets the write concern to Primary (w: 1), since no other member is left to acknowledge writes.',
              )}
            </AlertDescription>
          </Alert>
        ) : null}

        {replicaCount >= MAX_DEDICATED_DB_HA_REPLICA_COUNT ? (
          <div className="flex flex-col gap-3 rounded-lg border border-border bg-muted/30 px-3 py-3 sm:flex-row sm:items-center sm:justify-between">
            <p className="text-[12px] leading-relaxed text-muted-foreground">
              {t(
                'You have reached the maximum self-serve replica count. Contact sales if you need a custom high availability configuration.',
              )}
            </p>
            <Button
              variant="outline"
              size="sm"
              className="h-8 shrink-0 text-[13px]"
              asChild
            >
              <ContactSalesLink source="replicas" orgId={project?.teamId}>
                {t('Contact sales')}
              </ContactSalesLink>
            </Button>
          </div>
        ) : null}

        <div className="space-y-3">
          <p className="text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
            {t('Replica set topology')}
          </p>
          <div className="overflow-hidden rounded-lg border border-border">
            <DatabaseClusterPreview
              replicaCount={clusterPreview.displayReplicaCount}
              nodeStatuses={clusterPreview.nodeStatuses}
              nodeMetrics={nodeMetrics}
              proxy={clusterProxy}
              replicaNoun="secondary"
              withSectionDivider={false}
              interactive
              onRefresh={handleTopologyRefresh}
              isRefreshing={topologyRefreshing}
            />
          </div>
        </div>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReason
          reason={
            updateMutation.isPending
              ? undefined
              : updateDisabledReason(writeTooltip, replicasDirty, t)
          }
        >
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={writeDisabled || !replicasDirty}
            onClick={handleReplicasUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReason>
      </div>
    </div>
  )
}

export function MongoDatabaseWriteConcernCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const updateMutation = useUpdateMongoDatabaseReplication(
    projectId,
    databaseId,
  )
  const hasSecondaries = (database.replicas ?? 0) > 0
  const { replicas: replicationState } = useMongoDatabaseReplicas(
    projectId,
    databaseId,
    hasSecondaries,
  )
  const [syncMode, setSyncMode] = useState(database.syncMode || 'async')
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  useEffect(() => {
    setSyncMode(database.syncMode || 'async')
  }, [database.syncMode])

  const syncModeDirty = syncMode !== (database.syncMode || 'async')
  const enforcedSyncMode =
    hasSecondaries &&
    replicationState?.syncDegraded === true &&
    typeof replicationState.effectiveSyncMode === 'string'
      ? replicationState.effectiveSyncMode
      : null

  const handleSyncModeUpdate = () => {
    updateMutation.mutate(
      { syncMode },
      {
        onSuccess: () => toast.success(t('Write concern updated')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update write concern')),
          ),
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Write concern')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'Choose how many members must hold a write before the primary acknowledges it. This sets the default write concern for the replica set. Operations that pass their own write concern keep it.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <DisabledReason reason={writeTooltip} className="block w-full">
        <div className="w-full">
          <MongoWriteConcernPicker
            syncMode={syncMode}
            onSyncModeChange={setSyncMode}
            disabled={writeDisabled}
            disabledValues={
              hasSecondaries ? undefined : WRITE_CONCERNS_NEEDING_SECONDARIES
            }
            disabledValuesReason={t(
              'Add a secondary to use this write concern.',
            )}
          />
        </div>
      </DisabledReason>
      {!hasSecondaries || enforcedSyncMode ? (
        <div className="space-y-2 border-t border-border px-6 py-3">
          {!hasSecondaries ? (
            <p className="flex items-start gap-2 text-[12px] leading-relaxed text-muted-foreground">
              <Info className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              {t(
                'This replica set has no secondaries, so the primary acknowledges every write on its own. Add a secondary in Replica set to use a stronger write concern.',
              )}
            </p>
          ) : null}
          {enforcedSyncMode ? (
            <p className="flex items-start gap-2 text-[12px] leading-relaxed text-muted-foreground">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500" />
              {t(
                'Writes are currently acknowledged as {mode}, which is weaker than the selected write concern.',
              ).replace('{mode}', t(mongoWriteConcernLabel(enforcedSyncMode)))}
            </p>
          ) : null}
        </div>
      ) : null}
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReason
          reason={
            updateMutation.isPending
              ? undefined
              : updateDisabledReason(writeTooltip, syncModeDirty, t)
          }
        >
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={writeDisabled || !syncModeDirty}
            onClick={handleSyncModeUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReason>
      </div>
    </div>
  )
}

export function MongoDatabaseNetworkCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const updateMutation = useUpdateMongoDatabase(projectId, databaseId)
  const [idleTimeoutSeconds, setIdleTimeoutSeconds] = useState(
    String(database.networkIdleTimeoutSeconds ?? ''),
  )
  const [ipAllowlist, setIpAllowlist] = useState<string[]>(
    database.networkIPAllowlist ?? [],
  )
  const [ipInput, setIpInput] = useState('')
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  useEffect(() => {
    setIdleTimeoutSeconds(String(database.networkIdleTimeoutSeconds ?? ''))
    setIpAllowlist(database.networkIPAllowlist ?? [])
  }, [database.networkIdleTimeoutSeconds, database.networkIPAllowlist])

  const idleTimeoutDirty =
    idleTimeoutSeconds !== String(database.networkIdleTimeoutSeconds ?? '')
  const networkDirty =
    idleTimeoutDirty ||
    JSON.stringify(ipAllowlist) !==
      JSON.stringify(database.networkIPAllowlist ?? [])
  const idleTimeoutInvalid =
    idleTimeoutDirty &&
    !isWholeNumberInRange(
      idleTimeoutSeconds,
      IDLE_TIMEOUT_SECONDS_RANGE.min,
      IDLE_TIMEOUT_SECONDS_RANGE.max,
    )
  const networkInvalidReason = idleTimeoutInvalid
    ? rangeReason(
        IDLE_TIMEOUT_SECONDS_RANGE.min,
        IDLE_TIMEOUT_SECONDS_RANGE.max,
        t,
      )
    : undefined

  const trimmedIpInput = ipInput.trim()
  const ipAlreadyListed =
    trimmedIpInput !== '' && ipAllowlist.includes(trimmedIpInput)

  const addIpAddress = () => {
    if (!trimmedIpInput || ipAlreadyListed) return
    setIpAllowlist((prev) => [...prev, trimmedIpInput])
    setIpInput('')
  }

  const removeIpAddress = (value: string) => {
    setIpAllowlist((prev) => prev.filter((entry) => entry !== value))
  }

  const handleNetworkUpdate = () => {
    if (networkInvalidReason) return
    const trimmedIdleTimeout = idleTimeoutSeconds.trim()
    updateMutation.mutate(
      {
        networkIdleTimeoutSeconds:
          trimmedIdleTimeout === '' ? undefined : Number(trimmedIdleTimeout),
        networkIPAllowlist: ipAllowlist,
      },
      {
        onSuccess: () => toast.success(t('Network settings updated')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update network settings')),
          ),
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Network')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'Configure connection idle timeout and restrict access to specific IP addresses or CIDR ranges.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-4">
        <div className="space-y-2">
          <Label htmlFor="mongo-network-idle-timeout" className="text-[13px]">
            {t('Connection idle timeout (seconds)')}
          </Label>
          <DisabledReason reason={writeTooltip} className="w-full max-w-xs">
            <Input
              id="mongo-network-idle-timeout"
              type="number"
              min={IDLE_TIMEOUT_SECONDS_RANGE.min}
              max={IDLE_TIMEOUT_SECONDS_RANGE.max}
              value={idleTimeoutSeconds}
              onChange={(e) => setIdleTimeoutSeconds(e.target.value)}
              disabled={writeDisabled}
              aria-invalid={idleTimeoutInvalid || undefined}
              className="h-9 max-w-xs text-[13px]"
            />
          </DisabledReason>
          <p className="text-[12px] text-muted-foreground">
            {t(
              'Idle connections are closed after this many seconds. Set maxIdleTimeMS in your driver below this value so the connection pool retires connections first.',
            )}
          </p>
        </div>

        <div className="space-y-2">
          <Label className="text-[13px]">{t('IP allowlist')}</Label>
          <p className="text-[12px] text-muted-foreground">
            {t('Leave empty to allow connections from any IP address.')}
          </p>
          {ipAllowlist.length > 0 ? (
            <div className="flex flex-wrap gap-2">
              {ipAllowlist.map((entry) => (
                <span
                  key={entry}
                  className="inline-flex items-center gap-1 rounded-md border border-border bg-muted/40 px-2 py-1 text-[12px] font-mono text-foreground"
                >
                  {entry}
                  <DisabledReason reason={writeTooltip}>
                    <button
                      type="button"
                      className="text-muted-foreground hover:text-foreground disabled:cursor-not-allowed disabled:opacity-50"
                      onClick={() => removeIpAddress(entry)}
                      disabled={writeDisabled}
                      aria-label={t('Remove IP address')}
                    >
                      <X className="h-3 w-3" />
                    </button>
                  </DisabledReason>
                </span>
              ))}
            </div>
          ) : null}
          <div className="flex max-w-md gap-2">
            <DisabledReason reason={writeTooltip} className="flex-1">
              <Input
                value={ipInput}
                onChange={(e) => setIpInput(e.target.value)}
                placeholder={t('192.168.0.0/24')}
                disabled={writeDisabled}
                className="h-9 text-[13px] font-mono"
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault()
                    addIpAddress()
                  }
                }}
              />
            </DisabledReason>
            <DisabledReason
              reason={
                writeTooltip ??
                (ipAlreadyListed
                  ? t('This address is already in the allowlist.')
                  : !trimmedIpInput
                    ? t('Enter an IP address or CIDR range.')
                    : undefined)
              }
            >
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9 shrink-0 text-[13px]"
                onClick={addIpAddress}
                disabled={writeDisabled || !trimmedIpInput || ipAlreadyListed}
              >
                {t('Add')}
              </Button>
            </DisabledReason>
          </div>
        </div>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReason
          reason={
            updateMutation.isPending
              ? undefined
              : updateDisabledReason(
                  writeTooltip,
                  networkDirty,
                  t,
                  networkInvalidReason,
                )
          }
        >
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={writeDisabled || !networkDirty || !!networkInvalidReason}
            onClick={handleNetworkUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReason>
      </div>
    </div>
  )
}

export function MongoDatabasePitrCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { plan: organizationPlan } = useOrganizationPlan(project?.teamId)
  const { data: specificationsData } = useDatabaseSpecifications(
    projectId,
    MONGO_DATABASE_SPECS_SOURCE,
  )
  const updateMutation = useUpdateMongoDatabase(projectId, databaseId)
  const [pitrEnabled, setPitrEnabled] = useState(database.pitr === true)
  const [pitrRetentionDays, setPitrRetentionDays] = useState(
    String(database.pitrRetentionDays ?? ''),
  )
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  const specification = specificationsData?.specifications.find(
    (spec) => spec.slug === database.specification,
  )
  const pricing = getDedicatedDatabaseCreatePricing(
    organizationPlan,
    specification,
  )
  const basePrice = specification?.price ?? 0

  const pitrCost = calculateDedicatedDatabaseMonthlyCost({
    basePrice,
    replicaCount: 0,
    pitrEnabled: true,
    pricing,
  }).pitr
  const pitrRatePercent = Math.round(pricing.pitrRate * 100)

  const showPitrChargeAlert =
    features.billing && database.pitr !== true && pricing.pitrRate > 0
  const [pitrChargeBefore, pitrChargeAfter = ''] = t(
    'Enabling PITR will incur an additional charge of {amount} per month ({percent}% of your database price).',
  )
    .replace('{percent}', String(pitrRatePercent))
    .split('{amount}')

  useEffect(() => {
    setPitrEnabled(database.pitr === true)
    setPitrRetentionDays(String(database.pitrRetentionDays ?? ''))
  }, [database.pitr, database.pitrRetentionDays])

  const pitrRetentionDirty =
    pitrRetentionDays !== String(database.pitrRetentionDays ?? '')
  const pitrDirty =
    pitrEnabled !== (database.pitr === true) || pitrRetentionDirty
  // The retention is sent only while PITR is on, so only then is it checked.
  const pitrRetentionInvalid =
    pitrEnabled &&
    pitrRetentionDirty &&
    !isWholeNumberInRange(
      pitrRetentionDays,
      MIN_DEDICATED_DB_PITR_RETENTION_DAYS,
      MAX_DEDICATED_DB_PITR_RETENTION_DAYS,
    )
  const pitrInvalidReason = pitrRetentionInvalid
    ? rangeReason(
        MIN_DEDICATED_DB_PITR_RETENTION_DAYS,
        MAX_DEDICATED_DB_PITR_RETENTION_DAYS,
        t,
      )
    : undefined

  const handlePitrUpdate = () => {
    if (pitrInvalidReason) return
    const trimmedPitrRetention = pitrRetentionDays.trim()
    updateMutation.mutate(
      {
        pitr: pitrEnabled,
        pitrRetentionDays:
          pitrEnabled && trimmedPitrRetention !== ''
            ? Number(trimmedPitrRetention)
            : undefined,
      },
      {
        onSuccess: () => toast.success(t('PITR settings updated')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update PITR settings')),
          ),
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Point-in-time recovery (PITR)')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'Restore this database to any moment within the retention window. Recovery restores the closest earlier backup, then replays the oplog up to the moment you pick.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-4">
        <div className="flex items-center justify-between gap-4">
          <Label htmlFor="mongo-pitr-enabled" className="text-[13px]">
            {t('Enable PITR')}
          </Label>
          <DisabledReason reason={writeTooltip}>
            <Switch
              id="mongo-pitr-enabled"
              checked={pitrEnabled}
              onCheckedChange={setPitrEnabled}
              disabled={writeDisabled}
            />
          </DisabledReason>
        </div>

        {pitrEnabled ? (
          <div className="space-y-2">
            <Label htmlFor="mongo-pitr-retention" className="text-[13px]">
              {t('PITR retention (days)')}
            </Label>
            <p className="text-[12px] text-muted-foreground">
              {t(
                'Sets how far back you can restore. Recovery points older than this period are deleted, so choose a window that covers how long data issues may go unnoticed.',
              )}
            </p>
            <DisabledReason reason={writeTooltip} className="w-full max-w-xs">
              <Input
                id="mongo-pitr-retention"
                type="number"
                min={MIN_DEDICATED_DB_PITR_RETENTION_DAYS}
                max={MAX_DEDICATED_DB_PITR_RETENTION_DAYS}
                value={pitrRetentionDays}
                onChange={(e) => setPitrRetentionDays(e.target.value)}
                disabled={writeDisabled}
                aria-invalid={pitrRetentionInvalid || undefined}
                className="h-9 max-w-xs text-[13px]"
              />
            </DisabledReason>
          </div>
        ) : null}

        {showPitrChargeAlert ? (
          <Alert>
            <Info className="h-4 w-4" />
            <AlertDescription className="text-[12px]">
              <p>
                {pitrChargeBefore}
                <span className="font-medium text-foreground">
                  {formatCurrency(
                    pitrCost,
                    getSpecificationCurrency(specification),
                  )}
                </span>
                {pitrChargeAfter}
              </p>
            </AlertDescription>
          </Alert>
        ) : null}
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReason
          reason={
            updateMutation.isPending
              ? undefined
              : updateDisabledReason(
                  writeTooltip,
                  pitrDirty,
                  t,
                  pitrInvalidReason,
                )
          }
        >
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={writeDisabled || !pitrDirty || !!pitrInvalidReason}
            onClick={handlePitrUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReason>
      </div>
    </div>
  )
}

export function MongoDatabaseStorageCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const updateMutation = useUpdateMongoDatabase(projectId, databaseId)
  const { data: specificationsData } = useDatabaseSpecifications(
    projectId,
    MONGO_DATABASE_SPECS_SOURCE,
  )
  const storageDateRange = useMemo(() => getDefaultStorageUsageDateRange(), [])
  const storageUsageQuery = useDedicatedDatabaseStorageChart(
    projectId,
    databaseId,
    storageDateRange,
    true,
    DEFAULT_USAGE_CHART_INTERVAL,
  )
  const [storageAutoscaling, setStorageAutoscaling] = useState(
    database.storageAutoscaling === true,
  )
  const [autoscalingThreshold, setAutoscalingThreshold] = useState(
    String(database.storageAutoscalingThresholdPercent ?? ''),
  )
  const [autoscalingMaxGb, setAutoscalingMaxGb] = useState(
    String(database.storageAutoscalingMaxGb ?? ''),
  )
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  useEffect(() => {
    setStorageAutoscaling(database.storageAutoscaling === true)
    setAutoscalingThreshold(
      String(database.storageAutoscalingThresholdPercent ?? ''),
    )
    setAutoscalingMaxGb(String(database.storageAutoscalingMaxGb ?? ''))
  }, [
    database.storageAutoscaling,
    database.storageAutoscalingThresholdPercent,
    database.storageAutoscalingMaxGb,
  ])

  const thresholdDirty =
    autoscalingThreshold !==
    String(database.storageAutoscalingThresholdPercent ?? '')
  const maxGbDirty =
    autoscalingMaxGb !== String(database.storageAutoscalingMaxGb ?? '')
  const storageDirty =
    storageAutoscaling !== (database.storageAutoscaling === true) ||
    thresholdDirty ||
    maxGbDirty
  // The thresholds apply only while autoscaling is on, so only then are they
  // checked.
  const thresholdInvalid =
    storageAutoscaling &&
    thresholdDirty &&
    !isWholeNumberInRange(
      autoscalingThreshold,
      AUTOSCALING_THRESHOLD_RANGE.min,
      AUTOSCALING_THRESHOLD_RANGE.max,
    )
  const maxGbInvalid =
    storageAutoscaling &&
    maxGbDirty &&
    !isWholeNumberInRange(
      autoscalingMaxGb,
      AUTOSCALING_MAX_GB_RANGE.min,
      AUTOSCALING_MAX_GB_RANGE.max,
    )
  const storageInvalidReason = thresholdInvalid
    ? rangeReason(
        AUTOSCALING_THRESHOLD_RANGE.min,
        AUTOSCALING_THRESHOLD_RANGE.max,
        t,
      )
    : maxGbInvalid
      ? rangeReason(
          AUTOSCALING_MAX_GB_RANGE.min,
          AUTOSCALING_MAX_GB_RANGE.max,
          t,
        )
      : undefined

  const storageLimitGb = useMemo(() => {
    if (database.storage && database.storage > 0) {
      return database.storage
    }
    const rawSpec = specificationsData?.specifications?.find(
      (spec) => spec.slug === database.specification,
    )
    if (rawSpec?.includedStorage && rawSpec.includedStorage > 0) {
      return rawSpec.includedStorage
    }
    return null
  }, [
    database.specification,
    database.storage,
    specificationsData?.specifications,
  ])

  const storageLimitBytes = useMemo(() => {
    if (storageLimitGb == null || storageLimitGb <= 0) return null
    return storageLimitGb * 1_000_000_000
  }, [storageLimitGb])

  const storagePoints = storageUsageQuery.isError
    ? []
    : (storageUsageQuery.data?.chartPoints ?? [])
  const storageUsedBytes =
    storagePoints.length > 0
      ? getDedicatedDatabaseGaugeHeadline(storagePoints)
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

  const storageUsageTone = getStorageUsageTone(storageUsagePercent)
  const usageUnavailable = storageUsageQuery.isError
  // No placeholder bars: the frame shows a dash until the first reading lands.
  const usageKnown =
    !usageUnavailable &&
    (!storageUsageQuery.isLoading || storageUsedBytes != null)

  const handleStorageUpdate = () => {
    if (storageInvalidReason) return
    // Thresholds are sent only while autoscaling is on, the only time they
    // are shown and checked.
    const threshold = storageAutoscaling ? autoscalingThreshold.trim() : ''
    const maxGb = storageAutoscaling ? autoscalingMaxGb.trim() : ''
    updateMutation.mutate(
      {
        storageAutoscaling,
        storageAutoscalingThresholdPercent:
          threshold === '' ? undefined : Number(threshold),
        storageAutoscalingMaxGb: maxGb === '' ? undefined : Number(maxGb),
      },
      {
        onSuccess: () => toast.success(t('Storage settings updated')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update storage settings')),
          ),
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Storage')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'Configure automatic storage expansion when disk usage reaches a threshold.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-3">
        <div className="flex items-start justify-between gap-2">
          <Label className="text-[13px]">{t('Storage used')}</Label>
          <TooltipProvider delayDuration={0}>
            <Tooltip>
              <TooltipTrigger asChild>
                <button
                  type="button"
                  aria-label={t('About storage used')}
                  className="text-muted-foreground transition-colors hover:text-foreground"
                >
                  <Info className="h-3.5 w-3.5" />
                </button>
              </TooltipTrigger>
              <TooltipContent
                side="top"
                className="max-w-xs text-[12px] leading-relaxed"
              >
                <p>
                  {t(
                    'Storage used by this database instance compared to provisioned capacity.',
                  )}
                </p>
              </TooltipContent>
            </Tooltip>
          </TooltipProvider>
        </div>
        <div className="flex min-h-[18px] items-baseline gap-2">
          <span className="text-[15px] font-semibold tabular-nums text-foreground">
            {!usageKnown
              ? '-'
              : storageUsedBytes != null
                ? formatCompactBytes(storageUsedBytes)
                : '0B'}
          </span>
          {storageLimitBytes != null ? (
            <span className="text-[12px] text-muted-foreground">
              {t('/ {size} available').replace(
                '{size}',
                formatCompactBytes(storageLimitBytes),
              )}
              {storageUsagePercent != null
                ? ` · ${localizeDigits(storageUsagePercent.toFixed(1))}%`
                : null}
            </span>
          ) : null}
        </div>
        {usageUnavailable ? (
          <p className="text-[12px] text-muted-foreground">
            {t('Storage usage is unavailable right now.')}
          </p>
        ) : storageLimitBytes != null ? (
          <Progress
            value={
              storageUsagePercent != null
                ? Math.min(100, Math.max(0, storageUsagePercent))
                : 0
            }
            className={cn(
              'h-1.5',
              storageUsageTone === 'critical' &&
                '[&_[data-slot=progress-indicator]]:bg-red-500',
              storageUsageTone === 'warning' &&
                '[&_[data-slot=progress-indicator]]:bg-amber-500',
              storageUsageTone === 'normal' &&
                'bg-[var(--chart-brand)]/15 [&_[data-slot=progress-indicator]]:bg-[var(--chart-brand)]',
            )}
          />
        ) : null}
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-4">
        <div className="flex items-center justify-between gap-4">
          <Label htmlFor="mongo-storage-autoscaling" className="text-[13px]">
            {t('Storage autoscaling')}
          </Label>
          <DisabledReason reason={writeTooltip}>
            <Switch
              id="mongo-storage-autoscaling"
              checked={storageAutoscaling}
              onCheckedChange={setStorageAutoscaling}
              disabled={writeDisabled}
            />
          </DisabledReason>
        </div>

        {storageAutoscaling ? (
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
              <Label
                htmlFor="mongo-autoscaling-threshold"
                className="text-[13px]"
              >
                {t('Autoscaling threshold (%)')}
              </Label>
              <DisabledReason reason={writeTooltip} className="w-full">
                <Input
                  id="mongo-autoscaling-threshold"
                  type="number"
                  min={AUTOSCALING_THRESHOLD_RANGE.min}
                  max={AUTOSCALING_THRESHOLD_RANGE.max}
                  value={autoscalingThreshold}
                  onChange={(e) => setAutoscalingThreshold(e.target.value)}
                  disabled={writeDisabled}
                  aria-invalid={thresholdInvalid || undefined}
                  className="h-9 text-[13px]"
                />
              </DisabledReason>
            </div>
            <div className="space-y-2">
              <Label htmlFor="mongo-autoscaling-max-gb" className="text-[13px]">
                {t('Autoscaling max (GB)')}
              </Label>
              <DisabledReason reason={writeTooltip} className="w-full">
                <Input
                  id="mongo-autoscaling-max-gb"
                  type="number"
                  min={AUTOSCALING_MAX_GB_RANGE.min}
                  max={AUTOSCALING_MAX_GB_RANGE.max}
                  value={autoscalingMaxGb}
                  onChange={(e) => setAutoscalingMaxGb(e.target.value)}
                  disabled={writeDisabled}
                  aria-invalid={maxGbInvalid || undefined}
                  className="h-9 text-[13px]"
                />
              </DisabledReason>
            </div>
          </div>
        ) : null}
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReason
          reason={
            updateMutation.isPending
              ? undefined
              : updateDisabledReason(
                  writeTooltip,
                  storageDirty,
                  t,
                  storageInvalidReason,
                )
          }
        >
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={writeDisabled || !storageDirty || !!storageInvalidReason}
            onClick={handleStorageUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReason>
      </div>
    </div>
  )
}
