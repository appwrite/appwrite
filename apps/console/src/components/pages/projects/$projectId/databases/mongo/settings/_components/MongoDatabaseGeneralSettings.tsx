import { useEffect, useMemo, useState } from 'react'
import { CheckCircle2 } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Badge } from '@/components/ui/badge'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { SpecificationsUpgradeNote } from '@/components/global/shared/SpecificationsUpgradeNote'
import {
  hasLockedDatabaseSpecifications,
  mapDedicatedDatabaseSpecifications,
} from '@/lib/database-specs'
import {
  MONGO_DATABASE_SPECS_SOURCE,
  useCreateMongoDatabaseUpgrade,
  useDatabaseSpecifications,
  useProject,
  useUpdateMongoDatabase,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import { dedicatedDatabaseStatusBadgeVariant } from '@/lib/databases/dedicated-database-status'
import { MONGO_ENGINE_VERSIONS } from '@/lib/databases/engine-versions'
import { localizeResourceStatusLabel } from '@/lib/i18n/resource-status-labels'
import { useT } from '@/lib/i18n/translate'
import { DedicatedDatabaseVersionCard } from '../../../_components/DedicatedDatabaseVersionCard'
import { useMongoConnectDialog } from '../../_components/MongoConnectDialogContext'
import { DisabledReason } from './DisabledReason'
import {
  updateDisabledReason,
  useMongoSettingsWriteAccess,
  type MongoDatabaseSettingsCardProps,
} from './mongo-database-settings-card'

/** Default MongoDB port, used when the database does not report its own. */
const MONGO_DEFAULT_PORT = 27017

function replicaSetSummary(replicas: number, t: (text: string) => string) {
  if (replicas <= 0) return t('1 member (primary only)')
  if (replicas === 1) return t('1 primary, 1 secondary')
  return t('1 primary, {count} secondaries').replace(
    '{count}',
    String(replicas),
  )
}

export function MongoDatabaseNameCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const updateMutation = useUpdateMongoDatabase(projectId, databaseId)
  const [databaseName, setDatabaseName] = useState(database.name)
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  useEffect(() => {
    setDatabaseName(database.name)
  }, [database.name])

  const trimmedName = databaseName.trim()
  const dirty = trimmedName !== '' && trimmedName !== database.name

  const handleNameUpdate = () => {
    if (!dirty) return
    updateMutation.mutate(
      { name: trimmedName },
      {
        onSuccess: () => toast.success(t('Database name updated')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update database name')),
          ),
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Name')}
        </h3>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4">
        <p className="text-[13px] text-muted-foreground">
          {t(
            "Update your database's display name. This will be visible to all organization members.",
          )}
        </p>
        <div className="mt-3 max-w-sm">
          <DisabledReason reason={writeTooltip} className="w-full">
            <Input
              value={databaseName}
              onChange={(e) => setDatabaseName(e.target.value)}
              placeholder={t('Database name')}
              disabled={writeDisabled}
              className="h-9 border-border bg-background text-[13px] text-foreground placeholder:text-muted-foreground focus:border-border focus:ring-0"
            />
          </DisabledReason>
        </div>
      </div>
      <div className="px-6 py-4 border-t border-border bg-muted/30">
        <DisabledReason
          reason={
            updateMutation.isPending
              ? undefined
              : trimmedName === ''
                ? (writeTooltip ?? t('Enter a database name.'))
                : updateDisabledReason(writeTooltip, dirty, t)
          }
        >
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={writeDisabled || !dirty}
            onClick={handleNameUpdate}
          >
            {t('Update')}
          </Button>
        </DisabledReason>
      </div>
    </div>
  )
}

export function MongoDatabaseDetailsCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const connectDialog = useMongoConnectDialog()
  const updateMutation = useUpdateMongoDatabase(projectId, databaseId)
  const [paused, setPaused] = useState(database.status === 'paused')
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  useEffect(() => {
    setPaused(database.status === 'paused')
  }, [database.status])

  const canPauseResume =
    database.status === 'ready' || database.status === 'paused'
  const pausedDirty = (paused ? 'paused' : 'ready') !== database.status
  const endpoint = database.hostname
    ? `${database.hostname}:${database.connectionPort || MONGO_DEFAULT_PORT}`
    : ''

  const handlePausedUpdate = () => {
    if (!pausedDirty) return
    const nextStatus = paused ? 'paused' : 'ready'
    updateMutation.mutate(
      { status: nextStatus },
      {
        onSuccess: () =>
          toast.success(paused ? t('Database paused') : t('Database resumed')),
        onError: (error) => {
          setPaused(database.status === 'paused')
          toast.error(
            getErrorMessage(error, t('Failed to update database status')),
          )
        },
      },
    )
  }

  return (
    <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {database.name}
        </h3>
      </div>
      <div className="border-t border-border" />
      <div className="px-6 py-4 space-y-4">
        <div className="flex flex-wrap items-center gap-2">
          <Badge
            variant={dedicatedDatabaseStatusBadgeVariant(database.status)}
            className="text-[11px] capitalize"
          >
            {localizeResourceStatusLabel(database.status, t)}
          </Badge>
          {database.version ? (
            <span className="text-[12px] text-muted-foreground">
              MongoDB {database.version}
            </span>
          ) : null}
        </div>

        {canPauseResume ? (
          <div className="flex items-center gap-3">
            <DisabledReason reason={writeTooltip}>
              <Switch
                id="mongo-db-paused"
                checked={paused}
                onCheckedChange={setPaused}
                disabled={writeDisabled}
              />
            </DisabledReason>
            <Label
              htmlFor="mongo-db-paused"
              className="text-[13px] text-foreground"
            >
              {paused ? t('Paused') : t('Running')}
            </Label>
          </div>
        ) : null}

        <div className="space-y-1">
          <p className="text-[13px] text-muted-foreground">
            {t('Database ID')}:{' '}
            <span className="ms-1.5">
              <CopyableId id={database.$id} size="sm" />
            </span>
          </p>
          {endpoint ? (
            <p className="flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[13px] text-muted-foreground">
              <span>{t('Endpoint')}:</span>
              <CopyableId
                id={endpoint}
                size="sm"
                maxWidth={320}
                dir="ltr"
                copyToastLabel={t('Endpoint')}
              />
              {connectDialog ? (
                <Button
                  type="button"
                  variant="link"
                  size="sm"
                  className="h-auto p-0 text-[13px]"
                  onClick={connectDialog.openConnect}
                >
                  {t('Connection details')}
                </Button>
              ) : null}
            </p>
          ) : null}
          <p className="text-[13px] text-muted-foreground">
            {t('Replica set')}:{' '}
            <span className="text-foreground">
              {replicaSetSummary(database.replicas ?? 0, t)}
            </span>
          </p>
          <p className="text-[13px] text-muted-foreground">
            {t('Created')}:{' '}
            <DateTooltip
              date={database.$createdAt}
              showFormattedDate
              className="text-foreground"
            />
          </p>
          <p className="text-[13px] text-muted-foreground">
            {t('Last updated')}:{' '}
            <DateTooltip
              date={database.$updatedAt || database.$createdAt}
              showFormattedDate
              className="text-foreground"
            />
          </p>
          {database.networkMaxConnections > 0 ? (
            <p className="text-[13px] text-muted-foreground">
              {t('Max connections')}:{' '}
              <span className="text-foreground tabular-nums">
                {database.networkMaxConnections}
              </span>
            </p>
          ) : null}
        </div>
      </div>
      {canPauseResume ? (
        <div className="px-6 py-4 border-t border-border bg-muted/30">
          <DisabledReason
            reason={
              updateMutation.isPending
                ? undefined
                : updateDisabledReason(writeTooltip, pausedDirty, t)
            }
          >
            <Button
              size="sm"
              className="h-9 text-[13px]"
              disabled={writeDisabled || !pausedDirty}
              onClick={handlePausedUpdate}
            >
              {t('Update')}
            </Button>
          </DisabledReason>
        </div>
      ) : null}
    </div>
  )
}

export function MongoDatabaseVersionCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const upgrade = useCreateMongoDatabaseUpgrade(projectId, databaseId)
  return (
    <DedicatedDatabaseVersionCard
      engine="MongoDB"
      versions={MONGO_ENGINE_VERSIONS}
      database={database}
      canWrite={canWrite}
      disabledReason={canWrite ? null : (writeReason ?? null)}
      upgrade={upgrade}
      notes={[
        'At cutover, open connections are closed. MongoDB drivers reconnect on their own and retry eligible reads and writes.',
        'The feature compatibility version is raised to the new version once the upgrade completes.',
        'Check that your MongoDB drivers support the target version.',
      ]}
    />
  )
}

export function MongoDatabaseComputeTierCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const { project } = useProject(projectId)
  const { data: specificationsData, isLoading: specsLoading } =
    useDatabaseSpecifications(projectId, MONGO_DATABASE_SPECS_SOURCE)
  const updateMutation = useUpdateMongoDatabase(projectId, databaseId)
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    updateMutation.isPending,
  )

  const specs = useMemo(
    () =>
      mapDedicatedDatabaseSpecifications(specificationsData?.specifications),
    [specificationsData?.specifications],
  )

  const currentSpecIndex = useMemo(
    () => specs.findIndex((spec) => spec.id === database.specification),
    [specs, database.specification],
  )

  const handleSpecificationUpgrade = (specification: string) => {
    updateMutation.mutate(
      { specification },
      {
        onSuccess: () => toast.success(t('Compute tier update started')),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update compute tier')),
          ),
      },
    )
  }

  return (
    <div
      data-card-id="specification"
      className="rounded-xl border border-border bg-card/50 overflow-hidden"
    >
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Compute tier')}
        </h3>
        <p className="mt-2 text-[13px] text-muted-foreground">
          {t(
            'Change the compute tier for every member of the replica set. Members are resized one at a time. The primary steps down once, so open connections close and drivers reconnect and retry eligible operations. The connection string stays the same.',
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <Table>
        <TableHeader>
          <TableRow className="hover:bg-transparent border-b border-border bg-muted/40">
            <TableHead className="px-6 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
              {t('Tier')}
            </TableHead>
            <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
              CPU
            </TableHead>
            <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
              {t('Memory')}
            </TableHead>
            <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
              {t('Connections')}
            </TableHead>
            <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-end">
              {t('Price')}
            </TableHead>
            <TableHead className="px-6 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-end w-[120px]" />
          </TableRow>
        </TableHeader>
        <TableBody>
          {specs.length === 0 ? (
            <TableRow className="hover:bg-transparent">
              <TableCell
                colSpan={6}
                className="px-6 py-4 text-[13px] text-muted-foreground"
              >
                {specsLoading
                  ? t('Loading compute tiers...')
                  : t('Compute tiers are not available right now.')}
              </TableCell>
            </TableRow>
          ) : null}
          {specs.map((spec, index) => {
            const isCurrent = spec.id === database.specification
            const locked = spec.comingSoon === true
            const isHigherTier =
              !isCurrent && (currentSpecIndex < 0 || index > currentSpecIndex)
            const showUpgrade = !locked && isHigherTier

            return (
              <TableRow
                key={spec.id}
                className={cn(
                  'border-b border-border last:border-b-0',
                  isCurrent && 'bg-primary/5',
                )}
              >
                <TableCell className="px-6 py-3">
                  <span className="flex flex-wrap items-center gap-2">
                    <span className="text-[13px] font-medium text-foreground">
                      {spec.label}
                    </span>
                    {isCurrent ? (
                      <Badge
                        variant="success"
                        className="gap-1 text-[10px] shrink-0"
                      >
                        <CheckCircle2 className="h-3 w-3" />
                        {t('Current')}
                      </Badge>
                    ) : null}
                    {locked ? (
                      <Badge
                        variant="inactive"
                        className="text-[10px] shrink-0"
                      >
                        {t('Coming soon')}
                      </Badge>
                    ) : null}
                  </span>
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                  {spec.cpu}
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                  {spec.memory}
                </TableCell>
                <TableCell className="px-4 py-3 text-[13px] tabular-nums text-muted-foreground">
                  {spec.connections}
                </TableCell>
                <TableCell className="px-4 py-3 text-end text-[13px] font-medium tabular-nums text-foreground">
                  {spec.price}
                </TableCell>
                <TableCell className="px-6 py-3 text-end">
                  {showUpgrade ? (
                    <DisabledReason
                      reason={
                        updateMutation.isPending ? undefined : writeTooltip
                      }
                    >
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="h-8 text-[12px]"
                        disabled={writeDisabled}
                        onClick={() => handleSpecificationUpgrade(spec.id)}
                      >
                        {t('Upgrade')}
                      </Button>
                    </DisabledReason>
                  ) : null}
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
      {hasLockedDatabaseSpecifications(specs) ? (
        <div className="px-6 py-3">
          <SpecificationsUpgradeNote
            orgId={project?.teamId}
            analytics="mongo-spec-note-upgrade"
          />
        </div>
      ) : null}
    </div>
  )
}
