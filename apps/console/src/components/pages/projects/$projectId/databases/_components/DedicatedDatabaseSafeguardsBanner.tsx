import { useMemo, useState, type ReactNode } from 'react'
import { useLocation } from '@tanstack/react-router'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { ID, type Models } from '@appwrite.io/console'
import { Minus, Plus, ShieldAlert, X } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import {
  HeaderAlertBar,
  headerAlertGhostButtonClass,
  headerAlertOutlineButtonClass,
} from '@/components/global/shared/HeaderAlertBar'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { sdk } from '@/lib/appwrite/sdk'
import {
  calculateDedicatedDatabaseMonthlyCost,
  formatDedicatedAddonPrice,
  formatDedicatedMonthlyPrice,
  getDedicatedDatabaseCreatePricing,
  MAX_DEDICATED_DB_HA_REPLICA_COUNT,
} from '@/lib/database-create-pricing'
import { mapDedicatedDatabaseSpecifications } from '@/lib/database-specs'
import { planSupportsDedicatedDatabases } from '@/lib/databases/dedicated-database-plan'
import {
  dedicatedDatabaseSafeguardsBannerId,
  DEDICATED_DB_DAILY_BACKUP_POLICY,
  DEFAULT_DEDICATED_DB_PITR_RETENTION_DAYS,
  getDedicatedDatabaseSafeguardGaps,
  MAX_DEDICATED_DB_PITR_RETENTION_DAYS,
  MIN_DEDICATED_DB_PITR_RETENTION_DAYS,
  type DedicatedDatabaseSafeguard,
} from '@/lib/databases/dedicated-database-safeguards'
import { isDedicatedDatabaseReady } from '@/lib/databases/dedicated-database-status'
import { dedicatedDatabaseSourceFromEngine } from '@/lib/databases/dedicated-database-source'
import { useT } from '@/lib/i18n/translate'
import {
  useDatabaseSpecifications,
  useDismissConsoleBanner,
  useMysqlBackupPolicies,
  useOrganizationPlan,
  usePostgresBackupPolicies,
  useProject,
  useUpdateDedicatedDatabaseHa,
  useUpdateMysqlDatabase,
  useUpdatePostgresDatabase,
} from '@/lib/react-query/hooks'
import { isConsoleBannerDismissed, type UserPrefs } from '@/lib/user-prefs-keys'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useDatabaseAdminOperationsAccess } from './DatabaseOperationsLockContext'

type NativeDedicatedEngine = 'postgresql' | 'mysql'

type DedicatedDatabaseSafeguardsBannerProps = {
  projectId: string
  databaseId: string
  database: Models.DedicatedDatabase
  engine: NativeDedicatedEngine
}

const GAP_DESCRIPTIONS: Record<DedicatedDatabaseSafeguard, string> = {
  replicas: 'No read replicas, so a primary failure takes it offline.',
  pitr: 'Point-in-time recovery is off.',
  backups: 'No scheduled backups.',
}

const GAP_ACTIONS: Record<DedicatedDatabaseSafeguard, string> = {
  replicas: 'Add replicas',
  pitr: 'Enable PITR',
  backups: 'Add daily backup',
}

/**
 * Warns on a ready PostgreSQL or MySQL database that has no replicas, no PITR
 * or no backup policy, and adds each one after a confirmation that states
 * its monthly price.
 */
export function DedicatedDatabaseSafeguardsBanner({
  projectId,
  databaseId,
  database,
  engine,
}: DedicatedDatabaseSafeguardsBannerProps) {
  const t = useT()
  const { pathname } = useLocation()
  const { account } = useAuth()
  const { features } = useConsoleProfile()
  const { project } = useProject(projectId)
  const { plan } = useOrganizationPlan(project?.teamId)
  const dismissBanner = useDismissConsoleBanner()
  const { writeDisabled, writeTooltip } = useDatabaseAdminOperationsAccess()
  const [dialog, setDialog] = useState<DedicatedDatabaseSafeguard | null>(null)

  const ready = isDedicatedDatabaseReady(database.status)
  const backupsSupported = features.databaseBackups && ready
  const postgresPolicies = usePostgresBackupPolicies(
    backupsSupported && engine === 'postgresql' ? projectId : null,
    databaseId,
  )
  const mysqlPolicies = useMysqlBackupPolicies(
    backupsSupported && engine === 'mysql' ? projectId : null,
    databaseId,
  )
  const policies = engine === 'postgresql' ? postgresPolicies : mysqlPolicies
  const backupPolicyCount =
    backupsSupported && policies.isSuccess
      ? (policies.data?.policies.length ?? 0)
      : null

  const gaps = getDedicatedDatabaseSafeguardGaps(database, backupPolicyCount)
  const bannerId = dedicatedDatabaseSafeguardsBannerId(databaseId, gaps)
  const dismissed = isConsoleBannerDismissed(
    (account as { prefs?: UserPrefs } | null | undefined)?.prefs,
    bannerId,
  )
  // The settings and backups pages already manage these, and a banner there
  // would repeat the form under it.
  const onManagementPage =
    pathname.includes(`/${databaseId}/settings`) ||
    pathname.includes(`/${databaseId}/backups`)
  const visible =
    ready &&
    planSupportsDedicatedDatabases(plan) === true &&
    gaps.length > 0 &&
    !dismissed &&
    !onManagementPage

  if (!visible) return null

  return (
    <>
      <HeaderAlertBar
        variant="warning"
        icon={ShieldAlert}
        className="shrink-0"
        role="region"
        aria-label={t('Database safeguards')}
        action={
          <div className="flex flex-wrap items-center gap-2">
            {gaps.map((gap) => (
              <button
                key={gap}
                type="button"
                className={headerAlertOutlineButtonClass('warning')}
                disabled={writeDisabled}
                title={writeTooltip}
                onClick={() => setDialog(gap)}
              >
                {t(GAP_ACTIONS[gap])}
              </button>
            ))}
            {/* Pinned to the corner on phones, where the actions wrap and
                would leave the dismiss button on a row of its own. */}
            <button
              type="button"
              className={cn(
                headerAlertGhostButtonClass('warning'),
                'absolute end-2 top-2 px-2 sm:static sm:px-3',
              )}
              disabled={dismissBanner.isPending}
              aria-label={t('Dismiss banner')}
              onClick={() => dismissBanner.mutate(bannerId)}
            >
              <X className="size-4" />
            </button>
          </div>
        }
      >
        <p className="pe-8 font-semibold sm:pe-0">
          {t('This database is not fully protected')}
        </p>
        <p className="mt-1 font-normal text-[12px] opacity-90">
          {gaps.map((gap) => t(GAP_DESCRIPTIONS[gap])).join(' ')}
        </p>
      </HeaderAlertBar>

      <SafeguardDialogs
        projectId={projectId}
        databaseId={databaseId}
        database={database}
        engine={engine}
        plan={plan}
        showPrices={features.billing}
        dialog={dialog}
        onDialogChange={setDialog}
      />
    </>
  )
}

function SafeguardDialogs({
  projectId,
  databaseId,
  database,
  engine,
  plan,
  showPrices,
  dialog,
  onDialogChange,
}: {
  projectId: string
  databaseId: string
  database: Models.DedicatedDatabase
  engine: NativeDedicatedEngine
  plan: Models.BillingPlan | null | undefined
  showPrices: boolean
  dialog: DedicatedDatabaseSafeguard | null
  onDialogChange: (dialog: DedicatedDatabaseSafeguard | null) => void
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const source = useMemo(() => dedicatedDatabaseSourceFromEngine(engine), [engine])
  const { data: specifications } = useDatabaseSpecifications(
    showPrices ? projectId : null,
    source,
  )
  const [replicaCount, setReplicaCount] = useState(1)
  const [retentionDays, setRetentionDays] = useState(
    String(DEFAULT_DEDICATED_DB_PITR_RETENTION_DAYS),
  )

  const pricing = useMemo(
    () =>
      getDedicatedDatabaseCreatePricing(plan, specifications?.pricing ?? null),
    [plan, specifications?.pricing],
  )
  const basePriceUsd = useMemo(
    () =>
      mapDedicatedDatabaseSpecifications(specifications?.specifications).find(
        (spec) => spec.id === database.specification,
      )?.priceUsd ?? 0,
    [database.specification, specifications?.specifications],
  )
  // Without a price for this tier, say nothing rather than "$0".
  const priced = showPrices && basePriceUsd > 0
  const cost = calculateDedicatedDatabaseMonthlyCost({
    basePriceUsd,
    replicaCount,
    pitrEnabled: true,
    pricing,
  })

  const close = () => onDialogChange(null)

  const updateHa = useUpdateDedicatedDatabaseHa(projectId, databaseId, source)
  const updatePostgres = useUpdatePostgresDatabase(projectId, databaseId)
  const updateMysql = useUpdateMysqlDatabase(projectId, databaseId)
  const updateDatabase = engine === 'postgresql' ? updatePostgres : updateMysql

  const createPolicy = useMutation({
    mutationFn: () => {
      const projectSdk = sdk.forProject(projectId)
      const policy = {
        databaseId,
        policyId: ID.unique(),
        ...DEDICATED_DB_DAILY_BACKUP_POLICY,
        enabled: true,
      }
      return engine === 'postgresql'
        ? projectSdk.postgresql.createBackupPolicy(policy)
        : projectSdk.mysql.createBackupPolicy(policy)
    },
    onSuccess: async () => {
      toast.success(t('Daily backup policy created'))
      close()
      await queryClient.invalidateQueries({
        queryKey: ['dedicated-backup-policies', 'project', projectId, databaseId],
      })
    },
    onError: (error) =>
      toast.error(getErrorMessage(error, t('Failed to create backup policy'))),
  })

  const addReplicas = () =>
    updateHa.mutate(
      { replicas: replicaCount, name: database.name },
      {
        onSuccess: () => {
          toast.success(t('High availability settings updated'))
          close()
        },
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update high availability settings')),
          ),
      },
    )

  const parsedRetention = Number.parseInt(retentionDays, 10)
  const retentionValid =
    Number.isInteger(parsedRetention) &&
    parsedRetention >= MIN_DEDICATED_DB_PITR_RETENTION_DAYS &&
    parsedRetention <= MAX_DEDICATED_DB_PITR_RETENTION_DAYS

  const enablePitr = () =>
    updateDatabase.mutate(
      { pitr: true, pitrRetentionDays: parsedRetention },
      {
        onSuccess: () => {
          toast.success(t('PITR settings updated'))
          close()
        },
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to update PITR settings'))),
      },
    )

  return (
    <>
      <SafeguardDialog
        open={dialog === 'replicas'}
        onOpenChange={(open) => (open ? undefined : close())}
        title={t('Add read replicas')}
        description={t(
          'Replicas keep a copy of this database on separate nodes. One takes over if the primary fails, and they serve read traffic.',
        )}
        confirmLabel={t('Add replicas')}
        pending={updateHa.isPending}
        onConfirm={addReplicas}
      >
        <div className="flex items-center justify-between gap-4">
          <Label className="text-[13px]">{t('Replica count')}</Label>
          <div className="flex items-center gap-1.5" role="group">
            <Button
              type="button"
              variant="outline"
              size="icon"
              className="size-8"
              disabled={replicaCount <= 1}
              aria-label={t('Decrease replica count')}
              onClick={() => setReplicaCount((count) => Math.max(1, count - 1))}
            >
              <Minus className="size-3.5" />
            </Button>
            <span
              className="flex size-8 items-center justify-center rounded-md border border-border text-[13px] font-semibold tabular-nums"
              aria-live="polite"
            >
              {replicaCount}
            </span>
            <Button
              type="button"
              variant="outline"
              size="icon"
              className="size-8"
              disabled={replicaCount >= MAX_DEDICATED_DB_HA_REPLICA_COUNT}
              aria-label={t('Increase replica count')}
              onClick={() =>
                setReplicaCount((count) =>
                  Math.min(MAX_DEDICATED_DB_HA_REPLICA_COUNT, count + 1),
                )
              }
            >
              <Plus className="size-3.5" />
            </Button>
          </div>
        </div>
        {priced ? (
          <PriceRows
            rows={[
              {
                label: t('Price per replica'),
                value: formatDedicatedMonthlyPrice(
                  basePriceUsd * pricing.haReplicaRate,
                ),
              },
              {
                label: t('Additional cost'),
                value: formatDedicatedAddonPrice(cost.haReplicasUsd),
                strong: true,
              },
            ]}
          />
        ) : null}
      </SafeguardDialog>

      <SafeguardDialog
        open={dialog === 'pitr'}
        onOpenChange={(open) => (open ? undefined : close())}
        title={t('Enable point-in-time recovery')}
        description={t(
          'Restore this database to any moment within the retention window.',
        )}
        confirmLabel={t('Enable PITR')}
        pending={updateDatabase.isPending}
        confirmDisabled={!retentionValid}
        onConfirm={enablePitr}
      >
        <div className="flex items-center justify-between gap-4">
          <Label htmlFor="safeguards-pitr-retention" className="text-[13px]">
            {t('PITR retention (days)')}
          </Label>
          <Input
            id="safeguards-pitr-retention"
            type="number"
            min={MIN_DEDICATED_DB_PITR_RETENTION_DAYS}
            max={MAX_DEDICATED_DB_PITR_RETENTION_DAYS}
            value={retentionDays}
            onChange={(event) => setRetentionDays(event.target.value)}
            aria-invalid={!retentionValid}
            className="h-9 w-24 text-[13px]"
          />
        </div>
        {priced ? (
          <PriceRows
            rows={[
              {
                label: t('Additional cost'),
                value: formatDedicatedAddonPrice(cost.pitrUsd),
                strong: true,
              },
            ]}
          />
        ) : null}
      </SafeguardDialog>

      <ConfirmActionDialog
        open={dialog === 'backups'}
        onOpenChange={(open) => (open ? undefined : close())}
        title="Add a daily backup policy"
        description={t(
          'Back up this database every day at 02:00 UTC and keep each backup for 7 days.',
        )}
        confirmLabel="Add daily backup"
        isConfirming={createPolicy.isPending}
        onConfirm={() => createPolicy.mutate()}
      />
    </>
  )
}

function SafeguardDialog({
  open,
  onOpenChange,
  title,
  description,
  confirmLabel,
  pending,
  confirmDisabled,
  onConfirm,
  children,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  description: string
  confirmLabel: string
  pending: boolean
  confirmDisabled?: boolean
  onConfirm: () => void
  children: ReactNode
}) {
  const t = useT()

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!pending) onOpenChange(next)
      }}
    >
      <DialogContent className="sm:max-w-md p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {description}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-4 px-6 py-4">{children}</div>
        <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            className="h-9 text-[13px]"
            disabled={pending}
            onClick={() => onOpenChange(false)}
          >
            {t('Cancel')}
          </Button>
          <Button
            type="button"
            className="h-9 text-[13px]"
            disabled={pending || confirmDisabled}
            onClick={onConfirm}
          >
            {confirmLabel}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

function PriceRows({
  rows,
}: {
  rows: Array<{ label: string; value: string; strong?: boolean }>
}) {
  return (
    <dl className="space-y-2 rounded-lg border border-border bg-muted/30 px-3 py-3 text-[13px]">
      {rows.map((row) => (
        <div key={row.label} className="flex items-center justify-between gap-4">
          <dt className="text-muted-foreground">{row.label}</dt>
          <dd
            className={
              row.strong
                ? 'font-semibold tabular-nums text-foreground'
                : 'tabular-nums text-foreground'
            }
          >
            {row.value}
          </dd>
        </div>
      ))}
    </dl>
  )
}
