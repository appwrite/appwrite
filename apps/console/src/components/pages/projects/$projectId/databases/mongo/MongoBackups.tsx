import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { ID } from '@appwrite.io/console' // pragma: allowlist secret
import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { toast } from 'sonner'
import { formatDistanceToNow } from 'date-fns'
import {
  AlertCircle,
  Archive,
  CheckCircle2,
  CircleDashed,
  Clock,
  Copy,
  Pause,
  Pencil,
  Play,
  Plus,
  RotateCcw,
  Trash2,
  type LucideIcon,
} from 'lucide-react'
import { formatDateTime } from '@/lib/date-utils'
import {
  MONGO_BACKUPS_PAGE_SIZE,
  useCreateMongoBackup,
  useCreateMongoBackupPolicies,
  useCreateMongoBackupRestoration,
  useDeleteMongoBackupPolicy,
  useDeleteMongoBackups,
  useMongoBackupPolicies,
  useMongoBackups,
  useMongoDatabase,
  useMongoLatestPolicyBackups,
  useOrganizationPlan,
  useProject,
  useProjectDedicatedDatabases,
  useUpdateMongoBackupPolicy,
  type MongoBackupPolicyInput,
  type MongoBackupRestorationInput,
  type UpdateMongoBackupPolicyInput,
} from '@/lib/react-query/hooks'
import { Button } from '@/components/ui/button'
import { Badge } from '@/components/ui/badge'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { RowActionsMenuTrigger } from '@/components/global/shared/RowActionsMenuTrigger'
import { MenuItemContent } from '@/components/global/shared/ContextMenuIcon'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Pagination } from '@/components/global/shared/Pagination'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { EmptyState } from '@/components/global/shared/EmptyState'
import { cn } from '@/lib/utils'
import { localizeDigits } from '@/lib/i18n/currency'
import { getDateFnsLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { toByteCount } from '@/lib/utils/byte-display-unit'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { resolveOrganizationPlanDisplayLabel } from '@/lib/utils/plan-filter'
import { isEligiblePitrRestoreTarget } from '@/lib/databases/dedicated-pitr'
import {
  getBackupPoliciesPlanLimit,
  isBackupPoliciesAtPlanLimit,
  supportsAdvancedBackupPolicies,
} from '@/lib/databases/backup-policy-plan-limits'
import { PlanLimitWarning } from '../../shared/PlanLimitWarning'
import {
  BACKUPS_VIEW_CONTAINER,
  backupsViewArchivesColumnClass,
  backupsViewGridClass,
  backupsViewPoliciesColumnClass,
} from '../_components/backups-view-container'
import { BackupsEmptyState } from '../_components/BackupsEmptyState'
import { RestorePitrButton } from '../_components/RestorePitr'
import { useDatabaseAdminOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { useMongoDatabaseHeaderSlot } from './_components/MongoDatabaseHeaderSlotContext'
import { DisabledReason } from './settings/_components/DisabledReason'

type Translate = (text: string) => string

type BackupStatusVariant = 'completed' | 'failed' | 'pending' | 'processing'

const BACKUP_STATUS: Record<
  string,
  { label: string; icon: LucideIcon; badgeVariant: BackupStatusVariant }
> = {
  pending: { label: 'Pending', icon: Clock, badgeVariant: 'pending' },
  running: {
    label: 'Processing',
    icon: CircleDashed,
    badgeVariant: 'processing',
  },
  completed: {
    label: 'Complete',
    icon: CheckCircle2,
    badgeVariant: 'completed',
  },
  verified: {
    label: 'Verified',
    icon: CheckCircle2,
    badgeVariant: 'completed',
  },
  failed: { label: 'Failed', icon: AlertCircle, badgeVariant: 'failed' },
}

function getBackupStatus(status: string) {
  return (
    BACKUP_STATUS[status] ?? {
      label: 'Waiting',
      icon: Clock,
      badgeVariant: 'pending' as BackupStatusVariant,
    }
  )
}

function isRestorableBackup(backup: Models.DedicatedDatabaseBackup) {
  return backup.status === 'completed' || backup.status === 'verified'
}

function isManualBackup(backup: Models.DedicatedDatabaseBackup) {
  return backup.trigger === 'manual' || !backup.policyId
}

function formatBackupSize(bytes: number | bigint | undefined) {
  const n = toByteCount(bytes)
  if (n <= 0) return '-'
  if (n < 1_000_000) return `${localizeDigits((n / 1000).toFixed(2))} KB`
  if (n < 1_000_000_000) return `${localizeDigits((n / 1_000_000).toFixed(2))} MB`
  return `${localizeDigits((n / 1_000_000_000).toFixed(2))} GB`
}

// ------------------------------------------------------------- schedules --

type PolicyFrequency = 'hourly' | 'daily' | 'weekly' | 'monthly'
type DayOfMonth = 'first' | 'middle' | 'end'
type RetentionUnit = 'days' | 'weeks' | 'months' | 'years' | 'forever'

/** A schedule the policy form can build. Backup schedules run in UTC. */
type PolicySchedule = {
  frequency: PolicyFrequency
  /** `HH:MM`, UTC. */
  time: string
  /** 0 is Sunday, as in cron. */
  dayOfWeek: number
  dayOfMonth: DayOfMonth
}

type PolicyRetention = { unit: RetentionUnit; count: number }

type PolicyDraft = {
  name: string
  schedule: PolicySchedule
  retention: PolicyRetention
}

const HOURLY_SCHEDULE = '0 * * * *'
const FOREVER_RETENTION_DAYS = 36500
const DAY_OF_MONTH: Record<DayOfMonth, number> = {
  first: 1,
  middle: 15,
  end: 28,
}
const WEEKDAYS = [
  { value: 1, label: 'Monday' },
  { value: 2, label: 'Tuesday' },
  { value: 3, label: 'Wednesday' },
  { value: 4, label: 'Thursday' },
  { value: 5, label: 'Friday' },
  { value: 6, label: 'Saturday' },
  { value: 0, label: 'Sunday' },
]
const DEFAULT_POLICY_NAMES: Record<PolicyFrequency, string> = {
  hourly: 'Hourly backup',
  daily: 'Daily backup',
  weekly: 'Weekly backup',
  monthly: 'Monthly backup',
}

function emptyPolicyDraft(): PolicyDraft {
  return {
    name: '',
    schedule: {
      frequency: 'daily',
      time: '02:00',
      dayOfWeek: 1,
      dayOfMonth: 'first',
    },
    retention: { unit: 'days', count: 7 },
  }
}

function isDigits(value: string) {
  return (
    value.length > 0 && [...value].every((char) => char >= '0' && char <= '9')
  )
}

function scheduleToCron(schedule: PolicySchedule): string {
  if (schedule.frequency === 'hourly') return HOURLY_SCHEDULE
  const [hourPart = '', minutePart = ''] = schedule.time.split(':')
  const hour = Number.parseInt(hourPart, 10)
  const minute = Number.parseInt(minutePart, 10)
  const h = Number.isFinite(hour) ? hour : 2
  const m = Number.isFinite(minute) ? minute : 0
  if (schedule.frequency === 'weekly')
    return `${m} ${h} * * ${schedule.dayOfWeek}`
  if (schedule.frequency === 'monthly') {
    return `${m} ${h} ${DAY_OF_MONTH[schedule.dayOfMonth]} * *`
  }
  return `${m} ${h} * * *`
}

/** Reads back the schedules the form writes. Any other cron returns null. */
function cronToSchedule(cron: string): PolicySchedule | null {
  const parts = cron.trim().split(' ').filter(Boolean)
  if (parts.length !== 5) return null
  const base = {
    time: '02:00',
    dayOfWeek: 1,
    dayOfMonth: 'first' as DayOfMonth,
  }
  if (parts.join(' ') === HOURLY_SCHEDULE)
    return { ...base, frequency: 'hourly' }

  const [minute, hour, dayOfMonth, month, dayOfWeek] = parts
  if (!isDigits(minute) || !isDigits(hour) || month !== '*') return null
  const m = Number(minute)
  const h = Number(hour)
  if (m > 59 || h > 23) return null
  const time = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`

  if (dayOfMonth === '*' && dayOfWeek === '*') {
    return { ...base, frequency: 'daily', time }
  }
  if (dayOfMonth === '*' && isDigits(dayOfWeek) && Number(dayOfWeek) <= 6) {
    return { ...base, frequency: 'weekly', time, dayOfWeek: Number(dayOfWeek) }
  }
  if (dayOfWeek === '*') {
    const day = (Object.keys(DAY_OF_MONTH) as DayOfMonth[]).find(
      (key) => String(DAY_OF_MONTH[key]) === dayOfMonth,
    )
    if (day) return { ...base, frequency: 'monthly', time, dayOfMonth: day }
  }
  return null
}

function retentionToDays(retention: PolicyRetention) {
  if (retention.unit === 'forever') return FOREVER_RETENTION_DAYS
  const count = Math.max(1, Math.floor(retention.count) || 1)
  if (retention.unit === 'weeks') return count * 7
  if (retention.unit === 'months') return count * 30
  if (retention.unit === 'years') return count * 365
  return count
}

function daysToRetention(days: number): PolicyRetention {
  if (days >= FOREVER_RETENTION_DAYS) return { unit: 'forever', count: 1 }
  if (days >= 365 && days % 365 === 0)
    return { unit: 'years', count: days / 365 }
  if (days >= 30 && days % 30 === 0) return { unit: 'months', count: days / 30 }
  if (days >= 7 && days % 7 === 0) return { unit: 'weeks', count: days / 7 }
  return { unit: 'days', count: Math.max(1, days) }
}

function draftToPolicyFields(draft: PolicyDraft) {
  return {
    name: draft.name.trim() || DEFAULT_POLICY_NAMES[draft.schedule.frequency],
    schedule: scheduleToCron(draft.schedule),
    retention: retentionToDays(draft.retention),
  }
}

/** The next run of a schedule the form can read, in UTC. */
function getNextBackupDate(cron: string): Date | null {
  const schedule = cronToSchedule(cron)
  if (!schedule) return null
  const now = new Date()
  if (schedule.frequency === 'hourly') {
    const next = new Date(now)
    next.setUTCMinutes(0, 0, 0)
    next.setUTCHours(next.getUTCHours() + 1)
    return next
  }
  const [h = 0, m = 0] = schedule.time.split(':').map(Number)
  for (let offset = 0; offset <= 62; offset++) {
    const candidate = new Date(
      Date.UTC(
        now.getUTCFullYear(),
        now.getUTCMonth(),
        now.getUTCDate() + offset,
        h,
        m,
      ),
    )
    if (candidate <= now) continue
    if (
      schedule.frequency === 'weekly' &&
      candidate.getUTCDay() !== schedule.dayOfWeek
    ) {
      continue
    }
    if (
      schedule.frequency === 'monthly' &&
      candidate.getUTCDate() !== DAY_OF_MONTH[schedule.dayOfMonth]
    ) {
      continue
    }
    return candidate
  }
  return null
}

function describeSchedule(cron: string, t: Translate) {
  const schedule = cronToSchedule(cron)
  if (!schedule) return t('Runs on a custom schedule')
  if (schedule.frequency === 'hourly') return t('Runs hourly')
  if (schedule.frequency === 'weekly') {
    const day = WEEKDAYS.find((entry) => entry.value === schedule.dayOfWeek)
    return t('Runs weekly on {day} at {time} UTC')
      .replace('{day}', t(day?.label ?? 'Monday'))
      .replace('{time}', schedule.time)
  }
  if (schedule.frequency === 'monthly') {
    return t('Runs monthly on day {day} at {time} UTC')
      .replace('{day}', String(DAY_OF_MONTH[schedule.dayOfMonth]))
      .replace('{time}', schedule.time)
  }
  return t('Runs daily at {time} UTC').replace('{time}', schedule.time)
}

function describeRetention(retention: number, t: Translate) {
  if (retention >= FOREVER_RETENTION_DAYS) return t('Retained forever')
  if (retention === 7) return t('Retained for 1 week')
  if (retention === 1) return t('Retained for 1 day')
  return t('Retained for {count} days').replace('{count}', String(retention))
}

// ------------------------------------------------------------------ view --

type ViewProps = {
  projectId: string
  databaseId: string
}

export function View({ projectId, databaseId }: ViewProps) {
  const t = useT()
  useMongoDatabaseHeaderSlot({})
  const { project } = useProject(projectId)
  const { database } = useMongoDatabase(projectId, databaseId)
  const { canWrite, writeTooltip } = useDatabaseAdminOperationsAccess({
    permissionDeniedTooltip: t("You don't have permission to manage backups."),
  })
  const writeReason = canWrite ? undefined : writeTooltip
  const { plan: organizationPlan } = useOrganizationPlan(project?.teamId)
  const backupPoliciesLimit = getBackupPoliciesPlanLimit(organizationPlan)
  const planName = resolveOrganizationPlanDisplayLabel({
    planName: organizationPlan?.name ?? null,
    planId: organizationPlan?.$id,
  })
  const [backupsPage, setBackupsPage] = useState(1)
  const [backupsPageSize, setBackupsPageSize] = useState(
    MONGO_BACKUPS_PAGE_SIZE,
  )
  const [createPolicyDialogOpen, setCreatePolicyDialogOpen] = useState(false)
  const [manualBackupDialogOpen, setManualBackupDialogOpen] = useState(false)
  const [updatePolicyDialogOpen, setUpdatePolicyDialogOpen] = useState(false)
  const [deletePolicyDialogOpen, setDeletePolicyDialogOpen] = useState(false)
  const [restoreDialogOpen, setRestoreDialogOpen] = useState(false)
  const [deleteBackupDialogOpen, setDeleteBackupDialogOpen] = useState(false)
  const [bulkDeleteDialogOpen, setBulkDeleteDialogOpen] = useState(false)
  const [selectedPolicy, setSelectedPolicy] =
    useState<Models.BackupPolicy | null>(null)
  const [selectedBackup, setSelectedBackup] =
    useState<Models.DedicatedDatabaseBackup | null>(null)
  const [selectedBackups, setSelectedBackups] = useState<Set<string>>(new Set())

  const {
    data: policiesData,
    isLoading: policiesLoading,
    error: policiesError,
    isFetching: policiesFetching,
    refetch: refetchPolicies,
  } = useMongoBackupPolicies(projectId, databaseId)
  const {
    data: backupsData,
    isLoading: backupsLoading,
    error: backupsError,
    isFetching: backupsFetching,
    refetch: refetchBackups,
  } = useMongoBackups(projectId, databaseId, backupsPage - 1, backupsPageSize)

  const createPoliciesMutation = useCreateMongoBackupPolicies(
    projectId,
    databaseId,
  )
  const updatePolicyMutation = useUpdateMongoBackupPolicy(projectId, databaseId)
  const deletePolicyMutation = useDeleteMongoBackupPolicy(projectId, databaseId)
  const createBackupMutation = useCreateMongoBackup(projectId, databaseId)
  const deleteBackupsMutation = useDeleteMongoBackups(projectId, databaseId)
  const restorationMutation = useCreateMongoBackupRestoration(
    projectId,
    databaseId,
  )

  const policies: Models.BackupPolicy[] = policiesData?.policies || []
  const backups: Models.DedicatedDatabaseBackup[] = backupsData?.backups || []
  const { data: latestPolicyBackups } = useMongoLatestPolicyBackups(
    projectId,
    databaseId,
    policies,
  )
  const backupsTotal =
    typeof backupsData?.total === 'bigint'
      ? Number(backupsData.total)
      : backupsData?.total || 0
  const isAtBackupPoliciesLimit = isBackupPoliciesAtPlanLimit(
    policies.length,
    backupPoliciesLimit,
  )
  const createPolicyDisabledReason =
    writeReason ??
    (isAtBackupPoliciesLimit
      ? t("You've reached the limit for this resource on your plan")
      : undefined)

  const isPoliciesActuallyLoading =
    policiesLoading && policies.length === 0 && !policiesData
  const isBackupsActuallyLoading =
    backupsLoading && backups.length === 0 && !backupsData
  // A failed load shows its error in place of the list, not an empty state.
  const policiesLoadFailed = !!policiesError && !policiesData
  const backupsLoadFailed = !!backupsError && !backupsData
  const showsFirstRunEmptyState =
    !isPoliciesActuallyLoading &&
    !isBackupsActuallyLoading &&
    !policiesLoadFailed &&
    !backupsLoadFailed &&
    policies.length === 0 &&
    backupsTotal === 0

  useEffect(() => {
    setSelectedBackups(new Set())
    setBulkDeleteDialogOpen(false)
  }, [backupsPage, backupsPageSize])

  // Backups that are gone, such as those a partly failed delete removed,
  // leave the selection, so a retry deletes only the rest.
  useEffect(() => {
    if (!backupsData) return
    const listed = new Set(backupsData.backups.map((backup) => backup.$id))
    setSelectedBackups((current) => {
      const next = new Set([...current].filter((id) => listed.has(id)))
      return next.size === current.size ? current : next
    })
  }, [backupsData])

  // A delete can empty the last page: move to the page that is last now.
  const lastBackupsPage = Math.max(1, Math.ceil(backupsTotal / backupsPageSize))
  useEffect(() => {
    if (backupsData && backupsPage > lastBackupsPage) {
      setBackupsPage(lastBackupsPage)
    }
  }, [backupsData, backupsPage, lastBackupsPage])

  const handlePageChange = (page: number) => {
    setBackupsPage(page)
    setSelectedBackups(new Set())
  }

  const handlePageSizeChange = (size: number) => {
    setBackupsPageSize(size)
    setBackupsPage(1)
    setSelectedBackups(new Set())
  }

  const handleCreatePolicies = (items: MongoBackupPolicyInput[]) => {
    createPoliciesMutation.mutate(items, {
      onSuccess: ({ failure }) => {
        // Some policies were created: the dialog closes, since creating the
        // same set again would add those twice.
        if (failure) {
          toast.error(
            getErrorMessage(failure, t('Failed to create backup policy')),
          )
          setCreatePolicyDialogOpen(false)
          return
        }
        if (items.length === 1) {
          const [beforeName, afterName = ''] = t(
            '{name} policy has been created',
          ).split('{name}')
          toast.success(
            <div>
              {beforeName}
              <b>{items[0].name || t('Backup')}</b>
              {afterName}
            </div>,
          )
        } else {
          toast.success(t('Backup policies have been created'))
        }
        setCreatePolicyDialogOpen(false)
      },
      onError: (error) =>
        toast.error(
          getErrorMessage(error, t('Failed to create backup policy')),
        ),
    })
  }

  const handleUpdatePolicy = (input: UpdateMongoBackupPolicyInput) => {
    updatePolicyMutation.mutate(input, {
      onSuccess: () => {
        toast.success(t('Backup policy updated'))
        setUpdatePolicyDialogOpen(false)
      },
      onError: (error) =>
        toast.error(
          getErrorMessage(error, t('Failed to update backup policy')),
        ),
    })
  }

  const handleTogglePolicy = (policy: Models.BackupPolicy) => {
    const enabled = policy.enabled === false
    updatePolicyMutation.mutate(
      { policyId: policy.$id, enabled },
      {
        onSuccess: () =>
          toast.success(
            enabled ? t('Backup policy resumed') : t('Backup policy paused'),
          ),
        onError: (error) =>
          toast.error(
            getErrorMessage(error, t('Failed to update backup policy')),
          ),
      },
    )
  }

  const handleDeletePolicy = (policyId: string) => {
    deletePolicyMutation.mutate(policyId, {
      onSuccess: () => {
        toast.success(t('Backup policy has been deleted'))
        setDeletePolicyDialogOpen(false)
        setSelectedPolicy(null)
      },
      onError: (error) =>
        toast.error(
          getErrorMessage(error, t('Failed to delete backup policy')),
        ),
    })
  }

  const handleCreateBackup = () => {
    createBackupMutation.mutate(undefined, {
      onSuccess: () => {
        toast.success(t('Database backup has started'))
        setManualBackupDialogOpen(false)
      },
      onError: (error) =>
        toast.error(getErrorMessage(error, t('Failed to create backup'))),
    })
  }

  const handleDeleteBackup = (backupId: string) => {
    deleteBackupsMutation.mutate([backupId], {
      onSuccess: () => {
        toast.success(t('1 backup deleted'))
        setDeleteBackupDialogOpen(false)
        setSelectedBackup(null)
      },
      onError: (error) =>
        toast.error(getErrorMessage(error, t('Failed to delete backup'))),
    })
  }

  const confirmBulkDelete = () => {
    if (selectedBackups.size === 0) return
    const count = selectedBackups.size
    deleteBackupsMutation.mutate(Array.from(selectedBackups), {
      onSuccess: () => {
        toast.success(
          count === 1
            ? t('Backup deleted successfully')
            : t('Backups deleted successfully'),
        )
        setSelectedBackups(new Set())
        setBulkDeleteDialogOpen(false)
      },
      onError: (error) =>
        toast.error(getErrorMessage(error, t('Failed to delete backups'))),
    })
  }

  const handleRestore = (input: MongoBackupRestorationInput) => {
    restorationMutation.mutate(input, {
      onSuccess: () => {
        toast.success(
          input.restoreMode === 'copy' && !input.targetDatabaseId
            ? t('Restore started on a new database')
            : t('Database restore initiated'),
        )
        setRestoreDialogOpen(false)
        setSelectedBackup(null)
      },
      onError: (error) =>
        toast.error(getErrorMessage(error, t('Failed to restore backup'))),
    })
  }

  const showPlanLimitWarning =
    backupPoliciesLimit > 0 && policies.length >= backupPoliciesLimit * 0.5

  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      {organizationPlan !== undefined ? (
        <PlanLimitWarning
          currentCount={policies.length}
          limit={backupPoliciesLimit}
          planName={planName}
          resourceName="backup policies"
          resourceNameSingular="backup policy"
          orgId={project?.teamId}
          fullWidth
        />
      ) : null}
      <div
        className={cn(
          BACKUPS_VIEW_CONTAINER,
          'mx-auto w-full max-w-7xl px-4 pb-4 sm:px-6 sm:pb-6',
          !showPlanLimitWarning && 'mt-4 sm:mt-6',
          showPlanLimitWarning && 'pt-4 sm:pt-6',
        )}
      >
        {showsFirstRunEmptyState ? (
          <BackupsEmptyState
            docsPath="/docs/products/databases"
            onCreatePolicy={() => setCreatePolicyDialogOpen(true)}
            onManualBackup={() => setManualBackupDialogOpen(true)}
            createPolicyDisabled={!!createPolicyDisabledReason}
            createPolicyDisabledTooltip={createPolicyDisabledReason}
          />
        ) : (
          <div className={backupsViewGridClass}>
            <div className={backupsViewPoliciesColumnClass}>
              <div className="mb-4 flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <h3 className="text-[15px] font-semibold text-foreground">
                    {t('Policies')}
                  </h3>
                  <Badge
                    variant="secondary"
                    className="text-[12px] font-normal"
                  >
                    {backupPoliciesLimit > 0
                      ? `${policies.length}/${backupPoliciesLimit}`
                      : t('Unlimited')}
                  </Badge>
                </div>
                <DisabledReason reason={createPolicyDisabledReason}>
                  <Button
                    onClick={() => setCreatePolicyDialogOpen(true)}
                    variant="brandCta"
                    size="sm"
                    disabled={!!createPolicyDisabledReason}
                    className="h-8 gap-1.5 text-[12px] font-medium"
                  >
                    <Plus className="h-3.5 w-3.5" />
                    {t('Create policy')}
                  </Button>
                </DisabledReason>
              </div>
              <div className="flex-1">
                {isPoliciesActuallyLoading ? (
                  <div className="flex h-full min-h-[280px] items-center justify-center rounded-xl border border-border bg-card/50 py-12 text-center">
                    <div className="text-[13px] text-muted-foreground">
                      {t('Loading policies...')}
                    </div>
                  </div>
                ) : policiesLoadFailed ? (
                  <LoadError
                    title={t('Backup policies could not be loaded')}
                    error={policiesError}
                    retrying={policiesFetching}
                    onRetry={() => void refetchPolicies()}
                  />
                ) : policies.length === 0 ? (
                  <EmptyState
                    icon={Archive}
                    title={t('Ensure your data stays safe')}
                    description={t(
                      'Create a backup policy to automate regular and secure data protection.',
                    )}
                    isEmpty={true}
                    variant="card"
                    iconSize="md"
                    className="flex h-full min-h-[280px] flex-col items-center justify-center"
                  />
                ) : (
                  <div className="space-y-3">
                    {policies.map((policy) => {
                      const previousBackup =
                        latestPolicyBackups?.backups[policy.$id]
                      const paused = policy.enabled === false
                      const nextBackup = paused
                        ? null
                        : getNextBackupDate(policy.schedule)

                      return (
                        <div
                          key={policy.$id}
                          className="rounded-xl border border-border bg-card/50 overflow-hidden"
                        >
                          <div className="flex items-start justify-between gap-3 px-6 py-4">
                            <div className="min-w-0 flex-1">
                              <div className="mb-1 flex items-center gap-2">
                                <h4 className="truncate text-[14px] font-medium text-foreground">
                                  {policy.name || t('Unnamed policy')}
                                </h4>
                                {paused ? (
                                  <Badge
                                    variant="secondary"
                                    className="text-[12px] font-normal"
                                  >
                                    {t('Paused')}
                                  </Badge>
                                ) : null}
                              </div>
                              <p className="text-[13px] text-muted-foreground">
                                {describeSchedule(policy.schedule, t)} ·{' '}
                                {describeRetention(policy.retention, t)}
                              </p>
                            </div>
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <RowActionsMenuTrigger />
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align="end">
                                <MenuAction
                                  reason={writeReason}
                                  icon={Pencil}
                                  onSelect={() => {
                                    setSelectedPolicy(policy)
                                    setUpdatePolicyDialogOpen(true)
                                  }}
                                >
                                  {t('Update')}
                                </MenuAction>
                                <MenuAction
                                  reason={writeReason}
                                  icon={paused ? Play : Pause}
                                  onSelect={() => handleTogglePolicy(policy)}
                                >
                                  {paused ? t('Resume') : t('Pause')}
                                </MenuAction>
                                <MenuAction
                                  reason={writeReason}
                                  icon={Trash2}
                                  onSelect={() => {
                                    setSelectedPolicy(policy)
                                    setDeletePolicyDialogOpen(true)
                                  }}
                                >
                                  {t('Delete')}
                                </MenuAction>
                              </DropdownMenuContent>
                            </DropdownMenu>
                          </div>
                          <div className="border-t border-border" />
                          <div className="grid grid-cols-2 gap-4 px-6 py-4 text-[13px]">
                            <div>
                              <div className="mb-1.5 text-muted-foreground">
                                {t('Previous')}
                              </div>
                              <div className="flex items-center gap-1.5">
                                {previousBackup ? (
                                  <>
                                    <div className="h-2 w-2 shrink-0 rounded-full bg-green-500" />
                                    <DateTooltip
                                      date={previousBackup.$createdAt}
                                    />
                                  </>
                                ) : latestPolicyBackups ? (
                                  <>
                                    <div className="h-2 w-2 shrink-0 rounded-full bg-muted-foreground" />
                                    <span className="text-foreground">
                                      {t('No backups yet')}
                                    </span>
                                  </>
                                ) : (
                                  <span className="text-foreground">-</span>
                                )}
                              </div>
                            </div>
                            <div>
                              <div className="mb-1.5 text-muted-foreground">
                                {t('Next')}
                              </div>
                              <div className="text-foreground">
                                {nextBackup ? formatDateTime(nextBackup) : '-'}
                              </div>
                            </div>
                          </div>
                        </div>
                      )
                    })}
                  </div>
                )}
              </div>
            </div>

            <div className={backupsViewArchivesColumnClass}>
              <div className="mb-4 flex items-center justify-between">
                <h3 className="text-[15px] font-semibold text-foreground">
                  {t('Backups')}
                </h3>
                <div className="flex items-center gap-2">
                  {database ? (
                    <RestorePitrButton
                      projectId={projectId}
                      databaseId={databaseId}
                      database={database}
                      engine="mongodb"
                      canWrite={canWrite}
                    />
                  ) : null}
                  <DisabledReason reason={writeReason}>
                    <Button
                      variant="brandCta"
                      onClick={() => setManualBackupDialogOpen(true)}
                      size="sm"
                      disabled={!canWrite}
                      className="h-8 gap-1.5 text-[12px] font-medium"
                    >
                      <Plus className="h-3.5 w-3.5" />
                      {t('Manual backup')}
                    </Button>
                  </DisabledReason>
                </div>
              </div>
              <div className="flex-1">
                {isBackupsActuallyLoading ? (
                  <div className="flex h-full min-h-[280px] items-center justify-center rounded-xl border border-border bg-card/50 py-12 text-center">
                    <div className="text-[13px] text-muted-foreground">
                      {t('Loading backups...')}
                    </div>
                  </div>
                ) : backupsLoadFailed ? (
                  <LoadError
                    title={t('Backups could not be loaded')}
                    error={backupsError}
                    retrying={backupsFetching}
                    onRetry={() => void refetchBackups()}
                  />
                ) : backups.length === 0 ? (
                  <EmptyState
                    icon={Archive}
                    title={t('No backups yet')}
                    description={t(
                      'Create a manual backup or set up a policy to get started.',
                    )}
                    isEmpty={true}
                    variant="card"
                    iconSize="md"
                    className="flex h-full min-h-[280px] flex-col items-center justify-center"
                  />
                ) : (
                  <>
                    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
                      <Table>
                        <TableHeader>
                          <TableRow className="border-b border-border hover:bg-transparent">
                            <TableHead className="w-[50px] px-4 py-3">
                              <Checkbox
                                aria-label={t('Select all backups')}
                                checked={
                                  backups.length > 0 &&
                                  backups.every((backup) =>
                                    selectedBackups.has(backup.$id),
                                  )
                                }
                                onCheckedChange={(checked) => {
                                  setSelectedBackups(
                                    checked
                                      ? new Set(
                                          backups.map((backup) => backup.$id),
                                        )
                                      : new Set(),
                                  )
                                }}
                              />
                            </TableHead>
                            <TableHead className="w-[180px] px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
                              {t('Backup ID')}
                            </TableHead>
                            <TableHead className="w-[150px] px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
                              {t('Created')}
                            </TableHead>
                            <TableHead className="w-[100px] px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
                              {t('Size')}
                            </TableHead>
                            <TableHead className="w-[120px] px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
                              {t('Status')}
                            </TableHead>
                            <TableHead className="px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
                              {t('Policy')}
                            </TableHead>
                            <TableHead className="w-[100px] px-4 py-3 pe-4 text-end text-[12px] font-semibold uppercase tracking-wider text-muted-foreground" />
                          </TableRow>
                        </TableHeader>
                        <TableBody>
                          {backups.map((backup) => {
                            const status = getBackupStatus(backup.status)
                            const StatusIcon = status.icon
                            const policy = backup.policyId
                              ? policies.find(
                                  (item) => item.$id === backup.policyId,
                                )
                              : null

                            return (
                              <TableRow
                                key={backup.$id}
                                className="hover:bg-muted/50"
                              >
                                <TableCell className="px-4 py-3">
                                  <Checkbox
                                    aria-label={t('Select backup')}
                                    checked={selectedBackups.has(backup.$id)}
                                    onCheckedChange={(checked) => {
                                      const next = new Set(selectedBackups)
                                      if (checked) next.add(backup.$id)
                                      else next.delete(backup.$id)
                                      setSelectedBackups(next)
                                    }}
                                    onClick={(e) => e.stopPropagation()}
                                  />
                                </TableCell>
                                <TableCell className="px-4 py-3">
                                  <CopyableId
                                    id={backup.$id}
                                    size="sm"
                                    maxWidth={180}
                                  />
                                </TableCell>
                                <TableCell className="px-4 py-3">
                                  <DateTooltip
                                    date={backup.$createdAt}
                                    className="text-[12px] font-medium text-muted-foreground"
                                  />
                                </TableCell>
                                <TableCell className="px-4 py-3">
                                  <code className="font-mono text-[12px] text-muted-foreground">
                                    {formatBackupSize(backup.sizeBytes)}
                                  </code>
                                </TableCell>
                                <TableCell className="px-4 py-3">
                                  <Badge
                                    variant={status.badgeVariant}
                                    className="gap-1.5 text-[11px] font-medium"
                                  >
                                    <StatusIcon className="h-3 w-3" />
                                    {t(status.label)}
                                  </Badge>
                                </TableCell>
                                <TableCell className="px-4 py-3">
                                  {policy ? (
                                    <span className="text-[12px] text-foreground">
                                      {policy.name || t('Unnamed policy')}
                                    </span>
                                  ) : isManualBackup(backup) ? (
                                    <span className="text-[12px] text-muted-foreground">
                                      {t('Manual')}
                                    </span>
                                  ) : (
                                    <span className="text-[12px] text-muted-foreground">
                                      -
                                    </span>
                                  )}
                                </TableCell>
                                <TableCell className="px-4 py-3 pe-4 text-end">
                                  <div className="flex justify-end">
                                    <DropdownMenu>
                                      <DropdownMenuTrigger asChild>
                                        <RowActionsMenuTrigger />
                                      </DropdownMenuTrigger>
                                      <DropdownMenuContent align="end">
                                        {isRestorableBackup(backup) ? (
                                          <MenuAction
                                            reason={writeReason}
                                            icon={RotateCcw}
                                            onSelect={() => {
                                              setSelectedBackup(backup)
                                              setRestoreDialogOpen(true)
                                            }}
                                          >
                                            {t('Restore')}
                                          </MenuAction>
                                        ) : null}
                                        <DropdownMenuItem
                                          onClick={() => {
                                            void navigator.clipboard.writeText(
                                              backup.$id,
                                            )
                                            toast.success(
                                              t(
                                                'Backup ID copied to clipboard',
                                              ),
                                            )
                                          }}
                                        >
                                          <MenuItemContent icon={Copy}>
                                            {t('Copy ID')}
                                          </MenuItemContent>
                                        </DropdownMenuItem>
                                        <MenuAction
                                          reason={writeReason}
                                          icon={Trash2}
                                          onSelect={() => {
                                            setSelectedBackup(backup)
                                            setDeleteBackupDialogOpen(true)
                                          }}
                                        >
                                          {t('Delete')}
                                        </MenuAction>
                                      </DropdownMenuContent>
                                    </DropdownMenu>
                                  </div>
                                </TableCell>
                              </TableRow>
                            )
                          })}
                        </TableBody>
                      </Table>
                    </div>
                    {backupsTotal > 0 ? (
                      <div className="mt-4">
                        <Pagination
                          currentPage={backupsPage}
                          totalItems={backupsTotal}
                          pageSize={backupsPageSize}
                          pageSizeOptions={[12, 18, 36, 72]}
                          onPageChange={handlePageChange}
                          onPageSizeChange={handlePageSizeChange}
                          showTotal={true}
                          itemLabel={t('backups')}
                        />
                      </div>
                    ) : null}
                  </>
                )}
              </div>
            </div>
          </div>
        )}

        {selectedBackups.size > 0 ? (
          <div className="fixed inset-x-0 bottom-4 z-50 mx-auto w-fit max-w-[calc(100vw-2rem)]">
            <div className="flex items-center justify-between gap-3 rounded-lg border border-border bg-background px-6 py-3">
              <Badge variant="secondary" className="h-6 px-2.5">
                {selectedBackups.size > 1
                  ? t('{count} backups selected').replace(
                      '{count}',
                      String(selectedBackups.size),
                    )
                  : t('1 backup selected')}
              </Badge>
              <div className="flex items-center gap-2">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => setSelectedBackups(new Set())}
                  className="h-8 text-xs"
                >
                  {t('Cancel')}
                </Button>
                <DisabledReason reason={writeReason}>
                  <Button
                    variant="destructive"
                    size="sm"
                    onClick={() => setBulkDeleteDialogOpen(true)}
                    disabled={!canWrite || deleteBackupsMutation.isPending}
                    className="h-8 gap-2"
                  >
                    <Trash2 className="h-4 w-4" />
                    {t('Delete')}
                  </Button>
                </DisabledReason>
              </div>
            </div>
          </div>
        ) : null}

        <Dialog
          open={bulkDeleteDialogOpen}
          onOpenChange={setBulkDeleteDialogOpen}
        >
          <DialogContent className="p-0 sm:max-w-md">
            <DialogHeader className="px-6 pb-4 pt-6 text-start">
              <DialogTitle>{t('Delete backups')}</DialogTitle>
              <DialogDescription className="mt-2 text-[13px]">
                {selectedBackups.size > 1
                  ? t(
                      'Are you sure you want to delete the selected backups? This action cannot be undone.',
                    )
                  : t(
                      'Are you sure you want to delete this backup? This action cannot be undone.',
                    )}
              </DialogDescription>
            </DialogHeader>
            <DialogActions>
              <Button
                variant="outline"
                size="sm"
                className="h-9 text-[13px]"
                onClick={() => setBulkDeleteDialogOpen(false)}
                disabled={deleteBackupsMutation.isPending}
              >
                {t('Cancel')}
              </Button>
              <Button
                variant="destructive"
                size="sm"
                className="h-9 text-[13px]"
                onClick={confirmBulkDelete}
                disabled={deleteBackupsMutation.isPending}
              >
                {t('Delete')}
              </Button>
            </DialogActions>
          </DialogContent>
        </Dialog>

        <CreatePolicyDialog
          open={createPolicyDialogOpen}
          onOpenChange={setCreatePolicyDialogOpen}
          onSubmit={handleCreatePolicies}
          isLoading={createPoliciesMutation.isPending}
          existingPoliciesCount={policies.length}
          backupPoliciesLimit={backupPoliciesLimit}
        />

        {selectedPolicy ? (
          <UpdatePolicyDialog
            key={selectedPolicy.$id}
            open={updatePolicyDialogOpen}
            onOpenChange={setUpdatePolicyDialogOpen}
            policy={selectedPolicy}
            onSubmit={handleUpdatePolicy}
            isLoading={updatePolicyMutation.isPending}
          />
        ) : null}

        <CreateManualBackupDialog
          open={manualBackupDialogOpen}
          onOpenChange={setManualBackupDialogOpen}
          onSubmit={handleCreateBackup}
          isLoading={createBackupMutation.isPending}
          disabledReason={writeReason}
        />

        {selectedBackup ? (
          <RestoreBackupDialog
            key={selectedBackup.$id}
            open={restoreDialogOpen}
            onOpenChange={setRestoreDialogOpen}
            projectId={projectId}
            database={database}
            backup={selectedBackup}
            onSubmit={handleRestore}
            isLoading={restorationMutation.isPending}
          />
        ) : null}

        {selectedPolicy ? (
          <DeletePolicyDialog
            open={deletePolicyDialogOpen}
            onOpenChange={setDeletePolicyDialogOpen}
            policy={selectedPolicy}
            onConfirm={() => handleDeletePolicy(selectedPolicy.$id)}
            isLoading={deletePolicyMutation.isPending}
          />
        ) : null}

        {selectedBackup ? (
          <DeleteBackupDialog
            open={deleteBackupDialogOpen}
            onOpenChange={setDeleteBackupDialogOpen}
            backup={selectedBackup}
            onConfirm={() => handleDeleteBackup(selectedBackup.$id)}
            isLoading={deleteBackupsMutation.isPending}
          />
        ) : null}
      </div>
    </div>
  )
}

/** A list that failed to load, with its error and a way to load it again. */
function LoadError({
  title,
  error,
  retrying,
  onRetry,
}: {
  title: string
  error: unknown
  retrying: boolean
  onRetry: () => void
}) {
  const t = useT()
  return (
    <EmptyState
      icon={AlertCircle}
      title={title}
      description={getErrorMessage(error, t('Something went wrong'))}
      variant="card"
      iconSize="md"
      className="flex h-full min-h-[280px] flex-col items-center justify-center"
      action={
        <Button
          variant="outline"
          size="sm"
          className="h-8 text-[12px]"
          onClick={onRetry}
          disabled={retrying}
        >
          {t('Retry')}
        </Button>
      }
    />
  )
}

/** A write action in a row menu, disabled with its reason when writes are off. */
function MenuAction({
  reason,
  icon,
  onSelect,
  children,
}: {
  reason: string | undefined
  icon: LucideIcon
  onSelect: () => void
  children: string
}) {
  return (
    <DisabledReason reason={reason} className="flex w-full">
      <DropdownMenuItem
        disabled={!!reason}
        onClick={onSelect}
        className="w-full"
      >
        <MenuItemContent icon={icon}>{children}</MenuItemContent>
      </DropdownMenuItem>
    </DisabledReason>
  )
}

/** Dialog footer in the house layout: actions right, stacked on mobile. */
function DialogActions({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
      {children}
    </div>
  )
}

// ---------------------------------------------------------- policy fields --

function PolicyScheduleFields({
  idPrefix,
  schedule,
  onChange,
}: {
  idPrefix: string
  schedule: PolicySchedule
  onChange: (schedule: PolicySchedule) => void
}) {
  const t = useT()
  return (
    <div className="grid gap-4 sm:grid-cols-2">
      <div className="space-y-2">
        <Label htmlFor={`${idPrefix}-frequency`} className="text-[13px]">
          {t('Frequency')}
        </Label>
        <Select
          value={schedule.frequency}
          onValueChange={(value) =>
            onChange({ ...schedule, frequency: value as PolicyFrequency })
          }
        >
          <SelectTrigger
            id={`${idPrefix}-frequency`}
            className="h-9 w-full text-[13px]"
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="hourly">{t('Hourly')}</SelectItem>
            <SelectItem value="daily">{t('Daily')}</SelectItem>
            <SelectItem value="weekly">{t('Weekly')}</SelectItem>
            <SelectItem value="monthly">{t('Monthly')}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      {schedule.frequency !== 'hourly' ? (
        <div className="space-y-2">
          <Label htmlFor={`${idPrefix}-time`} className="text-[13px]">
            {t('Time (UTC)')}
          </Label>
          <Input
            id={`${idPrefix}-time`}
            type="time"
            value={schedule.time}
            onChange={(e) => onChange({ ...schedule, time: e.target.value })}
            className="h-9 text-[13px]"
          />
        </div>
      ) : null}
      {schedule.frequency === 'weekly' ? (
        <div className="space-y-2">
          <Label htmlFor={`${idPrefix}-day-of-week`} className="text-[13px]">
            {t('Day of week')}
          </Label>
          <Select
            value={String(schedule.dayOfWeek)}
            onValueChange={(value) =>
              onChange({ ...schedule, dayOfWeek: Number.parseInt(value, 10) })
            }
          >
            <SelectTrigger
              id={`${idPrefix}-day-of-week`}
              className="h-9 w-full text-[13px]"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {WEEKDAYS.map((day) => (
                <SelectItem key={day.value} value={String(day.value)}>
                  {t(day.label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      ) : null}
      {schedule.frequency === 'monthly' ? (
        <div className="space-y-2">
          <Label htmlFor={`${idPrefix}-day-of-month`} className="text-[13px]">
            {t('Day of month')}
          </Label>
          <Select
            value={schedule.dayOfMonth}
            onValueChange={(value) =>
              onChange({ ...schedule, dayOfMonth: value as DayOfMonth })
            }
          >
            <SelectTrigger
              id={`${idPrefix}-day-of-month`}
              className="h-9 w-full text-[13px]"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="first">{t('First of month')}</SelectItem>
              <SelectItem value="middle">{t('Middle (15th)')}</SelectItem>
              <SelectItem value="end">{t('End (28th)')}</SelectItem>
            </SelectContent>
          </Select>
        </div>
      ) : null}
    </div>
  )
}

function PolicyRetentionFields({
  idPrefix,
  retention,
  onChange,
}: {
  idPrefix: string
  retention: PolicyRetention
  onChange: (retention: PolicyRetention) => void
}) {
  const t = useT()
  return (
    <div className="grid gap-4 sm:grid-cols-2">
      <div className="space-y-2">
        <Label htmlFor={`${idPrefix}-retention`} className="text-[13px]">
          {t('Retention')}
        </Label>
        <Select
          value={retention.unit}
          onValueChange={(value) =>
            onChange({ ...retention, unit: value as RetentionUnit })
          }
        >
          <SelectTrigger
            id={`${idPrefix}-retention`}
            className="h-9 w-full text-[13px]"
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="days">{t('Days')}</SelectItem>
            <SelectItem value="weeks">{t('Weeks')}</SelectItem>
            <SelectItem value="months">{t('Months')}</SelectItem>
            <SelectItem value="years">{t('Years')}</SelectItem>
            <SelectItem value="forever">{t('Forever')}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      {retention.unit !== 'forever' ? (
        <div className="space-y-2">
          <Label
            htmlFor={`${idPrefix}-retention-count`}
            className="text-[13px]"
          >
            {t('Number')}
          </Label>
          <Input
            id={`${idPrefix}-retention-count`}
            type="number"
            min="1"
            value={retention.count}
            onChange={(e) =>
              onChange({
                ...retention,
                count: Number.parseInt(e.target.value, 10) || 1,
              })
            }
            className="h-9 text-[13px]"
          />
        </div>
      ) : null}
    </div>
  )
}

function PolicyNameField({
  idPrefix,
  name,
  frequency,
  onChange,
}: {
  idPrefix: string
  name: string
  frequency: PolicyFrequency
  onChange: (name: string) => void
}) {
  const t = useT()
  return (
    <div className="space-y-2">
      <Label htmlFor={`${idPrefix}-name`} className="text-[13px]">
        {t('Policy name')}
      </Label>
      <Input
        id={`${idPrefix}-name`}
        placeholder={t(DEFAULT_POLICY_NAMES[frequency])}
        value={name}
        onChange={(e) => onChange(e.target.value)}
        className="h-9 text-[13px]"
      />
    </div>
  )
}

// --------------------------------------------------------------- dialogs --

type PresetPolicy = 'hourly' | 'daily'

const PRESET_POLICIES: Record<
  PresetPolicy,
  Omit<MongoBackupPolicyInput, 'policyId'>
> = {
  hourly: {
    name: 'Hourly backup',
    schedule: HOURLY_SCHEDULE,
    retention: 1,
    enabled: true,
  },
  daily: {
    name: 'Daily backup',
    schedule: '0 2 * * *',
    retention: 7,
    enabled: true,
  },
}

function CreatePolicyDialog({
  open,
  onOpenChange,
  onSubmit,
  isLoading,
  existingPoliciesCount,
  backupPoliciesLimit,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  onSubmit: (policies: MongoBackupPolicyInput[]) => void
  isLoading: boolean
  existingPoliciesCount: number
  backupPoliciesLimit: number
}) {
  const t = useT()
  const [selectedPresets, setSelectedPresets] = useState<PresetPolicy[]>([])
  const [customPolicies, setCustomPolicies] = useState<PolicyDraft[]>([])

  const handleOpenChange = (nextOpen: boolean) => {
    if (!nextOpen) {
      setSelectedPresets([])
      setCustomPolicies([])
    }
    onOpenChange(nextOpen)
  }

  const handleSubmit = () => {
    const policies: MongoBackupPolicyInput[] = [
      ...selectedPresets.map((preset) => ({
        policyId: ID.unique(),
        ...PRESET_POLICIES[preset],
      })),
      ...customPolicies.map((draft) => ({
        policyId: ID.unique(),
        ...draftToPolicyFields(draft),
        enabled: true,
      })),
    ]
    if (policies.length === 0) return
    onSubmit(policies)
  }

  const totalPolicies = selectedPresets.length + customPolicies.length
  const remainingSlots =
    backupPoliciesLimit > 0
      ? Math.max(0, backupPoliciesLimit - existingPoliciesCount - totalPolicies)
      : null
  const canAddAnother = remainingSlots == null || remainingSlots > 0
  const supportsCustomPolicies =
    supportsAdvancedBackupPolicies(backupPoliciesLimit)
  const limitReason = t(
    "You've reached the limit for this resource on your plan",
  )

  const togglePreset = (preset: PresetPolicy, checked: boolean) => {
    if (!checked) {
      setSelectedPresets((current) => current.filter((item) => item !== preset))
      return
    }
    if (selectedPresets.includes(preset) || !canAddAnother) return
    setSelectedPresets((current) => [...current, preset])
  }

  const updateCustomPolicy = (index: number, draft: PolicyDraft) => {
    setCustomPolicies((current) =>
      current.map((item, itemIndex) => (itemIndex === index ? draft : item)),
    )
  }

  const presets: Array<{
    id: PresetPolicy
    label: string
    description: string
  }> = [
    ...(supportsCustomPolicies
      ? [
          {
            id: 'hourly' as const,
            label: t('Hourly'),
            description: t('Runs every hour, retained for 24 hours'),
          },
        ]
      : []),
    {
      id: 'daily',
      label: t('Daily'),
      description: t('Runs every day at 02:00 UTC, retained for 7 days'),
    },
  ]

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto p-0 sm:max-w-2xl">
        <DialogHeader className="px-6 pb-4 pt-6 text-start">
          <DialogTitle>{t('Create backup policy')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {supportsCustomPolicies
              ? t('Choose preset policies or create custom backup schedules.')
              : t(
                  'Your plan only supports the daily preset policy. Upgrade to create custom policies.',
                )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-6 px-6 py-4">
          <div className="space-y-3">
            <Label className="text-[13px]">{t('Preset policies')}</Label>
            <div className="space-y-2">
              {presets.map((preset) => {
                const checked = selectedPresets.includes(preset.id)
                const disabled = !checked && !canAddAnother
                return (
                  <DisabledReason
                    key={preset.id}
                    reason={disabled ? limitReason : undefined}
                    className="flex w-full"
                  >
                    <div
                      className={cn(
                        'flex w-full items-center gap-3 rounded-lg border border-border p-3',
                        disabled && 'opacity-60',
                      )}
                    >
                      <Checkbox
                        id={`mongo-policy-preset-${preset.id}`}
                        checked={checked}
                        disabled={disabled}
                        onCheckedChange={(value) =>
                          togglePreset(preset.id, value === true)
                        }
                      />
                      <Label
                        htmlFor={`mongo-policy-preset-${preset.id}`}
                        className="flex-1 cursor-pointer flex-col items-start gap-0.5"
                      >
                        <span className="text-[13px] font-medium">
                          {preset.label}
                        </span>
                        <span className="text-[12px] font-normal text-muted-foreground">
                          {preset.description}
                        </span>
                      </Label>
                    </div>
                  </DisabledReason>
                )
              })}
            </div>
          </div>

          {supportsCustomPolicies ? (
            <div className="space-y-3">
              <div className="flex items-center justify-between">
                <Label className="text-[13px]">{t('Custom policies')}</Label>
                <DisabledReason
                  reason={canAddAnother ? undefined : limitReason}
                >
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-8 text-[12px]"
                    disabled={!canAddAnother}
                    onClick={() => {
                      if (!canAddAnother) return
                      setCustomPolicies((current) => [
                        ...current,
                        emptyPolicyDraft(),
                      ])
                    }}
                  >
                    <Plus className="me-1.5 h-4 w-4" />
                    {t('Add custom policy')}
                  </Button>
                </DisabledReason>
              </div>

              {customPolicies.map((draft, index) => (
                <div
                  key={index}
                  className="overflow-hidden rounded-xl border border-border bg-card/50"
                >
                  <div className="flex items-center justify-between px-6 py-4">
                    <h4 className="text-[14px] font-medium text-foreground">
                      {t('Custom policy {number}').replace(
                        '{number}',
                        String(index + 1),
                      )}
                    </h4>
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon"
                          className="size-7 text-muted-foreground hover:text-foreground"
                          aria-label={t('Remove custom policy')}
                          onClick={() =>
                            setCustomPolicies((current) =>
                              current.filter(
                                (_, itemIndex) => itemIndex !== index,
                              ),
                            )
                          }
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </TooltipTrigger>
                      <TooltipContent className="max-w-xs">
                        <p className="text-xs">{t('Remove custom policy')}</p>
                      </TooltipContent>
                    </Tooltip>
                  </div>
                  <div className="border-t border-border" />
                  <div className="space-y-4 px-6 py-4">
                    <PolicyScheduleFields
                      idPrefix={`mongo-custom-policy-${index}`}
                      schedule={draft.schedule}
                      onChange={(schedule) =>
                        updateCustomPolicy(index, { ...draft, schedule })
                      }
                    />
                    <PolicyRetentionFields
                      idPrefix={`mongo-custom-policy-${index}`}
                      retention={draft.retention}
                      onChange={(retention) =>
                        updateCustomPolicy(index, { ...draft, retention })
                      }
                    />
                    <PolicyNameField
                      idPrefix={`mongo-custom-policy-${index}`}
                      name={draft.name}
                      frequency={draft.schedule.frequency}
                      onChange={(name) =>
                        updateCustomPolicy(index, { ...draft, name })
                      }
                    />
                  </div>
                </div>
              ))}
            </div>
          ) : null}
        </div>
        <DialogActions>
          <Button
            variant="outline"
            onClick={() => handleOpenChange(false)}
            disabled={isLoading}
          >
            {t('Cancel')}
          </Button>
          <DisabledReason
            reason={
              totalPolicies === 0 && !isLoading
                ? t('Select a preset or add a custom policy.')
                : undefined
            }
          >
            <Button
              onClick={handleSubmit}
              disabled={isLoading || totalPolicies === 0}
            >
              {t('Create')}
            </Button>
          </DisabledReason>
        </DialogActions>
      </DialogContent>
    </Dialog>
  )
}

function UpdatePolicyDialog({
  open,
  onOpenChange,
  policy,
  onSubmit,
  isLoading,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  policy: Models.BackupPolicy
  onSubmit: (input: UpdateMongoBackupPolicyInput) => void
  isLoading: boolean
}) {
  const t = useT()
  const initialSchedule = useMemo(
    () => cronToSchedule(policy.schedule),
    [policy.schedule],
  )
  const [name, setName] = useState(policy.name)
  const [enabled, setEnabled] = useState(policy.enabled !== false)
  const [schedule, setSchedule] = useState<PolicySchedule | null>(
    initialSchedule,
  )
  const [retention, setRetention] = useState<PolicyRetention>(() =>
    daysToRetention(policy.retention),
  )

  useEffect(() => {
    if (!open) return
    setName(policy.name)
    setEnabled(policy.enabled !== false)
    setSchedule(cronToSchedule(policy.schedule))
    setRetention(daysToRetention(policy.retention))
  }, [open, policy])

  const changes: UpdateMongoBackupPolicyInput = { policyId: policy.$id }
  const trimmedName = name.trim()
  if (trimmedName && trimmedName !== policy.name) changes.name = trimmedName
  if (enabled !== (policy.enabled !== false)) changes.enabled = enabled
  if (schedule) {
    const cron = scheduleToCron(schedule)
    if (cron !== policy.schedule) changes.schedule = cron
  }
  const retentionDays = retentionToDays(retention)
  if (retentionDays !== policy.retention) changes.retention = retentionDays
  const dirty = Object.keys(changes).length > 1

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto p-0 sm:max-w-xl">
        <DialogHeader className="px-6 pb-4 pt-6 text-start">
          <DialogTitle>{t('Update policy')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              'Change when this policy runs and how long its backups are kept. Backups it already took keep their current retention.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-5 px-6 py-4">
          <div className="flex items-start justify-between gap-4 rounded-lg border border-border p-3">
            <div className="space-y-0.5">
              <Label htmlFor="mongo-policy-enabled" className="text-[13px]">
                {enabled ? t('Active') : t('Paused')}
              </Label>
              <p className="text-[12px] text-muted-foreground">
                {t(
                  'A paused policy stops taking new backups. Its existing backups are kept until their retention expires.',
                )}
              </p>
            </div>
            <Switch
              id="mongo-policy-enabled"
              checked={enabled}
              onCheckedChange={setEnabled}
            />
          </div>
          {schedule ? (
            <PolicyScheduleFields
              idPrefix="mongo-update-policy"
              schedule={schedule}
              onChange={setSchedule}
            />
          ) : (
            <div className="space-y-1.5">
              <Label className="text-[13px]">{t('Schedule')}</Label>
              <p className="text-[13px] text-muted-foreground">
                <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-[12px] text-foreground">
                  {policy.schedule}
                </code>{' '}
                {t(
                  '(UTC). This schedule was set through the API and can only be changed there.',
                )}
              </p>
            </div>
          )}
          <PolicyRetentionFields
            idPrefix="mongo-update-policy"
            retention={retention}
            onChange={setRetention}
          />
          <PolicyNameField
            idPrefix="mongo-update-policy"
            name={name}
            frequency={schedule?.frequency ?? 'daily'}
            onChange={setName}
          />
        </div>
        <DialogActions>
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={isLoading}
          >
            {t('Cancel')}
          </Button>
          <DisabledReason
            reason={!dirty && !isLoading ? t('No changes to save.') : undefined}
          >
            <Button
              onClick={() => onSubmit(changes)}
              disabled={isLoading || !dirty}
            >
              {t('Update')}
            </Button>
          </DisabledReason>
        </DialogActions>
      </DialogContent>
    </Dialog>
  )
}

function CreateManualBackupDialog({
  open,
  onOpenChange,
  onSubmit,
  isLoading,
  disabledReason,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  onSubmit: () => void
  isLoading: boolean
  disabledReason: string | undefined
}) {
  const t = useT()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="p-0 sm:max-w-md">
        <DialogHeader className="px-6 pb-4 pt-6 text-start">
          <DialogTitle>{t('Create manual backup')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              'Manual backups are retained forever unless manually deleted. Use for major data changes or rollback safeguards.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="px-6 py-4">
          <Alert>
            <AlertCircle className="h-4 w-4" />
            <AlertDescription className="text-[13px]">
              <b>
                {t(
                  'Depending on the size of your data, this may take a while.',
                )}
              </b>
            </AlertDescription>
          </Alert>
        </div>
        <DialogActions>
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={isLoading}
          >
            {t('Cancel')}
          </Button>
          <DisabledReason reason={isLoading ? undefined : disabledReason}>
            <Button onClick={onSubmit} disabled={isLoading || !!disabledReason}>
              {t('Create')}
            </Button>
          </DisabledReason>
        </DialogActions>
      </DialogContent>
    </Dialog>
  )
}

type RestoreTarget = 'same' | 'new' | 'other'

function RestoreBackupDialog({
  open,
  onOpenChange,
  projectId,
  database,
  backup,
  onSubmit,
  isLoading,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  database: Models.DedicatedDatabase | null | undefined
  backup: Models.DedicatedDatabaseBackup
  onSubmit: (input: MongoBackupRestorationInput) => void
  isLoading: boolean
}) {
  const t = useT()
  const [target, setTarget] = useState<RestoreTarget>('same')
  const [targetName, setTargetName] = useState('')
  const [targetDatabaseId, setTargetDatabaseId] = useState('')
  const [confirmRestore, setConfirmRestore] = useState(false)
  const { databases: projectDatabases } = useProjectDedicatedDatabases(
    open ? projectId : undefined,
  )
  const backupStatus = getBackupStatus(backup.status)
  const StatusIcon = backupStatus.icon

  const targets = useMemo(
    () =>
      database
        ? projectDatabases.filter((candidate) =>
            isEligiblePitrRestoreTarget(database, candidate),
          )
        : [],
    [database, projectDatabases],
  )

  useEffect(() => {
    if (!open) return
    setTarget('same')
    setTargetName('')
    setTargetDatabaseId('')
    setConfirmRestore(false)
  }, [open])

  // A copy restores a full backup onto a separate database. Incremental
  // backups depend on the chain in this database, so they restore in place.
  const copyUnavailableReason =
    backup.type === 'incremental'
      ? t('Incremental backups can only be restored into this database.')
      : undefined
  const otherUnavailableReason =
    copyUnavailableReason ??
    (targets.length === 0
      ? t('No other ready MongoDB database on the same version is available.')
      : undefined)

  const submitReason = isLoading
    ? undefined
    : target === 'other' && !targetDatabaseId
      ? t('Select a target database.')
      : !confirmRestore
        ? t('Confirm the restore to continue.')
        : undefined

  const handleSubmit = () => {
    if (target === 'same') {
      onSubmit({ backupId: backup.$id, restoreMode: 'in_place' })
    } else if (target === 'new') {
      onSubmit({
        backupId: backup.$id,
        restoreMode: 'copy',
        targetName: targetName.trim() || undefined,
      })
    } else if (targetDatabaseId) {
      onSubmit({ backupId: backup.$id, restoreMode: 'copy', targetDatabaseId })
    }
  }

  const options: Array<{
    value: RestoreTarget
    label: string
    description: string
    disabledReason?: string
  }> = [
    {
      value: 'same',
      label: t('This database'),
      description: t('Replace all data in this database with the backup.'),
    },
    {
      value: 'new',
      label: t('New database'),
      description: t(
        'Provision a separate database from the backup. This database keeps running unchanged.',
      ),
      disabledReason: copyUnavailableReason,
    },
    {
      value: 'other',
      label: t('Another database'),
      description: t(
        'Replace the data in another ready MongoDB database on the same version.',
      ),
      disabledReason: otherUnavailableReason,
    },
  ]

  const confirmText =
    target === 'new'
      ? t(
          'I understand that a new database will be created from this backup and billed separately.',
        )
      : target === 'other'
        ? t(
            'I understand that all data in the selected database will be permanently replaced by this backup.',
          )
        : t(
            'I understand that all current database data will be permanently replaced by this backup.',
          )

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto p-0 sm:max-w-2xl">
        <DialogHeader className="px-6 pb-4 pt-6 text-start">
          <DialogTitle>{t('Restore backup')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              'Restore this backup into this database, a new database, or another MongoDB database in this project.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-5 px-6 py-4">
          <div className="overflow-hidden rounded-xl border border-border bg-card/50">
            <div className="px-6 py-4">
              <h3 className="text-[15px] font-semibold text-foreground">
                {t('Archive snapshot')}
              </h3>
            </div>
            <div className="border-t border-border" />
            <div className="grid grid-cols-2 gap-x-6 gap-y-3 px-6 py-4 text-[13px]">
              <div className="flex flex-col gap-0.5">
                <span className="text-muted-foreground">{t('Created')}</span>
                <span className="text-foreground">
                  {formatDateTime(backup.$createdAt)}
                </span>
              </div>
              <div className="flex flex-col gap-0.5">
                <span className="text-muted-foreground">{t('Size')}</span>
                <span className="text-foreground">
                  {formatBackupSize(backup.sizeBytes)}
                </span>
              </div>
              <div className="flex flex-col gap-0.5">
                <span className="text-muted-foreground">{t('Status')}</span>
                <Badge
                  variant={backupStatus.badgeVariant}
                  className="w-fit gap-1.5 text-[11px] font-medium"
                >
                  <StatusIcon className="h-3 w-3" />
                  {t(backupStatus.label)}
                </Badge>
              </div>
              <div className="flex flex-col gap-0.5">
                <span className="text-muted-foreground">{t('Age')}</span>
                <span className="text-foreground">
                  {formatDistanceToNow(new Date(backup.$createdAt), {
                    addSuffix: true,
                    locale: getDateFnsLocale(),
                  })}
                </span>
              </div>
            </div>
          </div>

          <div>
            <h3 className="mb-4 text-[15px] font-semibold text-foreground">
              {t('Restore target')}
            </h3>
            <RadioGroup
              value={target}
              onValueChange={(value) => {
                setTarget(value as RestoreTarget)
                setConfirmRestore(false)
              }}
              className="grid gap-3 sm:grid-cols-3"
              disabled={isLoading}
            >
              {options.map((option) => {
                const disabled = !!option.disabledReason
                return (
                  <Label
                    key={option.value}
                    htmlFor={`mongo-restore-${option.value}`}
                    className={cn(
                      'flex items-start gap-3 rounded-lg border p-4 transition-colors',
                      disabled
                        ? 'cursor-not-allowed opacity-60'
                        : 'cursor-pointer',
                      target === option.value
                        ? 'border-primary/50 bg-muted/50'
                        : 'border-border bg-card/50 hover:bg-muted/30',
                    )}
                  >
                    <RadioGroupItem
                      value={option.value}
                      id={`mongo-restore-${option.value}`}
                      className="mt-0.5 shrink-0"
                      disabled={disabled}
                    />
                    <div className="min-w-0 flex-1 space-y-2">
                      <span className="block text-[13px] font-semibold text-foreground">
                        {option.label}
                      </span>
                      <p className="text-[12px] font-normal leading-snug text-muted-foreground">
                        {option.disabledReason ?? option.description}
                      </p>
                    </div>
                  </Label>
                )
              })}
            </RadioGroup>
          </div>

          {target === 'new' ? (
            <div className="space-y-2">
              <Label
                htmlFor="mongo-restore-target-name"
                className="text-[13px]"
              >
                {t('Database name')}
              </Label>
              <Input
                id="mongo-restore-target-name"
                value={targetName}
                maxLength={128}
                onChange={(e) => setTargetName(e.target.value)}
                // The API's default name when none is sent; not translated.
                placeholder={`${database?.name ?? t('Database')} (restored)`}
                className="h-9 text-[13px]"
              />
              <p className="text-[12px] text-muted-foreground">
                {t(
                  'The new database uses the same version, compute tier and replica set size as this one, and is billed as a separate database.',
                )}
              </p>
            </div>
          ) : null}

          {target === 'other' ? (
            <div className="space-y-2">
              <Label
                htmlFor="mongo-restore-target-database"
                className="text-[13px]"
              >
                {t('Target database')}
              </Label>
              <Select
                value={targetDatabaseId}
                onValueChange={setTargetDatabaseId}
              >
                <SelectTrigger
                  id="mongo-restore-target-database"
                  className="h-9 w-full text-[13px]"
                >
                  <SelectValue placeholder={t('Select a database')} />
                </SelectTrigger>
                <SelectContent>
                  {targets.map((candidate) => (
                    <SelectItem key={candidate.$id} value={candidate.$id}>
                      {candidate.name || candidate.$id}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          ) : null}

          <div className="rounded-lg border border-border bg-muted/30 p-4">
            <div className="flex items-start gap-3">
              <Checkbox
                id="mongo-confirm-restore"
                checked={confirmRestore}
                onCheckedChange={(checked) =>
                  setConfirmRestore(checked === true)
                }
                className="mt-0.5"
              />
              <Label
                htmlFor="mongo-confirm-restore"
                className="flex-1 cursor-pointer text-[13px] font-normal text-foreground"
              >
                {confirmText}
              </Label>
            </div>
          </div>
        </div>
        <DialogActions>
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={isLoading}
          >
            {t('Cancel')}
          </Button>
          <DisabledReason reason={submitReason}>
            <Button
              onClick={handleSubmit}
              disabled={isLoading || !!submitReason}
            >
              {t('Restore')}
            </Button>
          </DisabledReason>
        </DialogActions>
      </DialogContent>
    </Dialog>
  )
}

function DeletePolicyDialog({
  open,
  onOpenChange,
  policy,
  onConfirm,
  isLoading,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  policy: Models.BackupPolicy
  onConfirm: () => void
  isLoading: boolean
}) {
  const t = useT()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="p-0 sm:max-w-md">
        <DialogHeader className="px-6 pb-4 pt-6 text-start">
          <DialogTitle>{t('Delete policy')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t('Are you sure you want to delete the policy')}{' '}
            <strong>{policy.name || t('Unnamed policy')}</strong>?{' '}
            {t('This action cannot be undone.')}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="px-6 py-4">
          <Alert>
            <AlertCircle className="h-4 w-4" />
            <AlertDescription className="text-[13px]">
              {t(
                'Backups already taken by this policy are kept until their retention expires.',
              )}
            </AlertDescription>
          </Alert>
        </div>
        <DialogActions>
          <Button
            variant="outline"
            size="sm"
            className="h-9 text-[13px]"
            onClick={() => onOpenChange(false)}
            disabled={isLoading}
          >
            {t('Cancel')}
          </Button>
          <Button
            variant="destructive"
            size="sm"
            className="h-9 text-[13px]"
            onClick={onConfirm}
            disabled={isLoading}
          >
            {t('Delete')}
          </Button>
        </DialogActions>
      </DialogContent>
    </Dialog>
  )
}

function DeleteBackupDialog({
  open,
  onOpenChange,
  backup,
  onConfirm,
  isLoading,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  backup: Models.DedicatedDatabaseBackup
  onConfirm: () => void
  isLoading: boolean
}) {
  const t = useT()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="p-0 sm:max-w-md">
        <DialogHeader className="px-6 pb-4 pt-6 text-start">
          <DialogTitle>{t('Delete backup')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t('Are you sure you want to delete the backup from')}{' '}
            <strong>{formatDateTime(backup.$createdAt)}</strong>?{' '}
            {t('This action cannot be undone.')}
          </DialogDescription>
        </DialogHeader>
        <DialogActions>
          <Button
            variant="outline"
            size="sm"
            className="h-9 text-[13px]"
            onClick={() => onOpenChange(false)}
            disabled={isLoading}
          >
            {t('Cancel')}
          </Button>
          <Button
            variant="destructive"
            size="sm"
            className="h-9 text-[13px]"
            onClick={onConfirm}
            disabled={isLoading}
          >
            {t('Delete')}
          </Button>
        </DialogActions>
      </DialogContent>
    </Dialog>
  )
}
