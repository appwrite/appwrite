import { useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'
import type { Models } from '@appwrite.io/console' // pragma: allowlist secret
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  useCreateMongoDatabaseFailover,
  useMongoDatabaseReplicas,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import { localizeResourceStatusLabel } from '@/lib/i18n/resource-status-labels'
import { useT } from '@/lib/i18n/translate'
import { DisabledReason } from './DisabledReason'
import {
  useMongoSettingsWriteAccess,
  type MongoDatabaseSettingsCardProps,
} from './mongo-database-settings-card'

function isPrimaryRole(role: string) {
  return role.trim().toLowerCase() === 'primary'
}

function isPlaceholderMemberId(id: string) {
  return id.startsWith('__')
}

function getMemberId(
  member: Models.DedicatedDatabaseMember,
  index: number,
): string {
  const rawId =
    member.$id ||
    (member as { id?: string }).id ||
    `${member.role || 'member'}-${index}`
  return String(rawId)
}

function sortMembers(
  members: Models.DedicatedDatabaseMember[],
): Models.DedicatedDatabaseMember[] {
  return [...members].sort((left, right) => {
    if (isPrimaryRole(left.role)) return -1
    if (isPrimaryRole(right.role)) return 1
    return getMemberId(left, 0).localeCompare(getMemberId(right, 0))
  })
}

/**
 * Always list the primary plus every configured secondary. While members are
 * still joining the replica set the API can return a partial list, so the
 * missing slots are filled in to match the configured count.
 */
function expandReplicaSetMembers(
  members: Models.DedicatedDatabaseMember[],
  configuredReplicaCount: number,
): Models.DedicatedDatabaseMember[] {
  const sorted = sortMembers(members)
  const primary = sorted.find((member) => isPrimaryRole(member.role))
  const secondaries = sorted.filter((member) => !isPrimaryRole(member.role))
  const targetSecondaries = Math.max(
    Math.max(0, Math.floor(configuredReplicaCount)),
    secondaries.length,
  )

  // Members without a primary role: keep API order rather than inventing one.
  if (!primary && sorted.length > 0) {
    return sorted
  }

  const result: Models.DedicatedDatabaseMember[] = []

  if (primary) {
    result.push(primary)
  } else if (targetSecondaries > 0) {
    result.push({
      $id: '__primary__',
      role: 'primary',
      status: 'provisioning',
      lagSeconds: 0,
    })
  } else {
    return []
  }

  for (let index = 0; index < targetSecondaries; index++) {
    const existing = secondaries[index]
    if (existing) {
      result.push(existing)
    } else {
      result.push({
        $id: `__secondary_${index + 1}__`,
        role: 'replica',
        status: 'provisioning',
        lagSeconds: 0,
      })
    }
  }

  return result
}

function getMemberStatusVariant(
  status: string,
): 'success' | 'warning' | 'error' | 'info' | 'processing' {
  const normalized = status.trim().toLowerCase()
  if (normalized === 'active') return 'success'
  if (normalized === 'provisioning' || normalized === 'starting') {
    return 'processing'
  }
  if (normalized === 'failed') return 'error'
  if (normalized === 'pending') return 'warning'
  if (normalized === 'notfound') return 'error'
  return 'info'
}

function formatMemberStatus(status: string, t: ReturnType<typeof useT>) {
  const normalized = status.trim().toLowerCase()
  if (normalized === 'active') return t('Active')
  if (normalized === 'provisioning') return t('Provisioning')
  if (normalized === 'starting') return t('Starting')
  if (normalized === 'failed') return t('Failed')
  if (normalized === 'pending') return t('Pending')
  if (normalized === 'notfound') return t('Not found')
  return status
}

function formatLagSeconds(
  role: string,
  lagSeconds: number | null | undefined,
  t: ReturnType<typeof useT>,
) {
  // The primary is the source of the oplog; lag only applies to secondaries.
  if (isPrimaryRole(role)) return '-'
  if (lagSeconds == null || !Number.isFinite(lagSeconds)) return t('N/A')
  return t('{seconds}s lag').replace('{seconds}', String(lagSeconds))
}

function getMemberLabel(
  member: Models.DedicatedDatabaseMember,
  secondaryIndex: number,
  t: ReturnType<typeof useT>,
) {
  if (isPrimaryRole(member.role)) return t('Primary')
  return t('Secondary {number}').replace('{number}', String(secondaryIndex))
}

export function MongoDatabasePrimaryCard({
  projectId,
  databaseId,
  database,
  canWrite,
  writeReason,
}: MongoDatabaseSettingsCardProps) {
  const t = useT()
  const hasSecondaries = (database.replicas ?? 0) > 0
  const { replicas, members, isLoading } = useMongoDatabaseReplicas(
    projectId,
    databaseId,
    hasSecondaries,
  )
  const failoverMutation = useCreateMongoDatabaseFailover(projectId, databaseId)
  const [selectedMemberId, setSelectedMemberId] = useState<string | null>(null)
  const [confirmOpen, setConfirmOpen] = useState(false)
  const { writeDisabled, writeTooltip } = useMongoSettingsWriteAccess(
    canWrite,
    writeReason,
    failoverMutation.isPending,
  )

  const configuredReplicaCount =
    typeof replicas?.replicas === 'number'
      ? replicas.replicas
      : (database.replicas ?? 0)
  const displayMembers = useMemo(
    () => expandReplicaSetMembers(members, configuredReplicaCount),
    [members, configuredReplicaCount],
  )
  const primaryMember = displayMembers.find((member) =>
    isPrimaryRole(member.role),
  )
  const failoverTargets = displayMembers.filter(
    (member) =>
      !isPrimaryRole(member.role) &&
      !isPlaceholderMemberId(getMemberId(member, 0)),
  )

  useEffect(() => {
    if (!selectedMemberId) return
    if (!failoverTargets.some((member) => member.$id === selectedMemberId)) {
      setSelectedMemberId(null)
    }
  }, [failoverTargets, selectedMemberId])

  const databaseBusy = database.status !== 'ready'
  const busyTooltip = databaseBusy
    ? t(
        'Failover is unavailable while the database status is {status}.',
      ).replace('{status}', localizeResourceStatusLabel(database.status, t))
    : undefined

  const selectedMember = failoverTargets.find(
    (member) => member.$id === selectedMemberId,
  )
  const selectedIsActive =
    selectedMember?.status.trim().toLowerCase() === 'active'
  const promoteDisabled =
    writeDisabled || databaseBusy || !selectedMember || !selectedIsActive

  const promoteTooltip = failoverMutation.isPending
    ? undefined
    : (writeTooltip ??
      busyTooltip ??
      (!selectedMember
        ? t('Select a secondary to promote.')
        : !selectedIsActive
          ? t('Only active secondaries can be promoted to primary.')
          : undefined))

  const handlePromote = () => {
    if (!selectedMemberId || isPlaceholderMemberId(selectedMemberId)) return
    failoverMutation.mutate(
      { targetReplicaId: selectedMemberId },
      {
        onSuccess: () => {
          toast.success(t('Failover started'))
          setConfirmOpen(false)
          setSelectedMemberId(null)
        },
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to start failover'))),
      },
    )
  }

  if (!hasSecondaries) return null

  let secondaryCounter = 0

  return (
    <>
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Primary member')}
          </h3>
          <p className="mt-2 text-[13px] text-muted-foreground">
            {t(
              'Choose which member of the replica set accepts writes. Promoting a secondary steps the current primary down and elects the selected member.',
            )}
          </p>
        </div>
        <div className="border-t border-border" />
        {isLoading && displayMembers.length === 0 ? (
          <div className="px-6 py-4">
            <p className="text-[13px] text-muted-foreground">
              {t('Loading replica set members...')}
            </p>
          </div>
        ) : displayMembers.length === 0 ? (
          <div className="px-6 py-4">
            <p className="text-[13px] text-muted-foreground">
              {t('No replica set members are available yet.')}
            </p>
          </div>
        ) : (
          <>
            <RadioGroup
              value={selectedMemberId ?? undefined}
              onValueChange={setSelectedMemberId}
              className="w-full gap-0"
            >
              <Table>
                <TableHeader>
                  <TableRow className="hover:bg-transparent border-b border-border">
                    <TableHead className="w-[40px] px-6 py-3" />
                    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                      {t('Member')}
                    </TableHead>
                    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                      {t('Role')}
                    </TableHead>
                    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
                      {t('Status')}
                    </TableHead>
                    <TableHead className="px-6 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-end">
                      {t('Replication lag')}
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {displayMembers.map((member, index) => {
                    const memberId = getMemberId(member, index)
                    const isPrimary = isPrimaryRole(member.role)
                    const isPlaceholder = isPlaceholderMemberId(memberId)
                    const secondaryIndex = isPrimary ? 0 : ++secondaryCounter
                    const label = getMemberLabel(member, secondaryIndex, t)
                    const rowDisabled =
                      writeDisabled || databaseBusy || isPlaceholder
                    const rowReason =
                      writeTooltip ??
                      busyTooltip ??
                      (isPlaceholder
                        ? t('This member has not joined the replica set yet.')
                        : undefined)

                    return (
                      <TableRow key={`${member.role}-${memberId}-${index}`}>
                        <TableCell className="px-6 py-3">
                          {isPrimary ? (
                            <span className="inline-block size-4" aria-hidden />
                          ) : (
                            <DisabledReason
                              reason={rowDisabled ? rowReason : undefined}
                            >
                              <RadioGroupItem
                                value={memberId}
                                id={`mongo-primary-target-${memberId}`}
                                disabled={rowDisabled}
                                aria-label={label}
                              />
                            </DisabledReason>
                          )}
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <Label
                            htmlFor={
                              isPrimary
                                ? undefined
                                : `mongo-primary-target-${memberId}`
                            }
                            className={cn(
                              'text-[13px] font-medium text-foreground',
                              !isPrimary && !rowDisabled && 'cursor-pointer',
                              rowDisabled && !isPrimary && 'cursor-not-allowed',
                            )}
                          >
                            {label}
                          </Label>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <span className="text-[13px] text-muted-foreground">
                            {isPrimary ? t('Primary') : t('Secondary')}
                          </span>
                        </TableCell>
                        <TableCell className="px-4 py-3">
                          <Badge
                            variant={getMemberStatusVariant(member.status)}
                            className="text-[10px] shrink-0"
                          >
                            {formatMemberStatus(member.status, t)}
                          </Badge>
                        </TableCell>
                        <TableCell className="px-6 py-3 text-end">
                          <span className="text-[13px] tabular-nums text-muted-foreground">
                            {formatLagSeconds(
                              member.role,
                              member.lagSeconds,
                              t,
                            )}
                          </span>
                        </TableCell>
                      </TableRow>
                    )
                  })}
                </TableBody>
              </Table>
            </RadioGroup>

            {primaryMember ? (
              <div className="px-6 py-3">
                <p className="text-[12px] leading-relaxed text-muted-foreground">
                  {t(
                    'Connections go through the database endpoint, which follows the current primary. During an election, open connections are closed and drivers reconnect on the same connection string.',
                  )}
                </p>
              </div>
            ) : null}
          </>
        )}
        <div className="px-6 py-4 border-t border-border bg-muted/30">
          <DisabledReason reason={promoteTooltip}>
            <Button
              size="sm"
              className="h-9 text-[13px]"
              disabled={promoteDisabled}
              onClick={() => setConfirmOpen(true)}
            >
              {t('Promote to primary')}
            </Button>
          </DisabledReason>
        </div>
      </div>

      <AlertDialog open={confirmOpen} onOpenChange={setConfirmOpen}>
        <AlertDialogContent className="sm:max-w-md p-0">
          <AlertDialogHeader className="px-6 pt-6 pb-4 text-start">
            <AlertDialogTitle>{t('Promote to primary')}</AlertDialogTitle>
            <AlertDialogDescription className="text-[13px] mt-2">
              {selectedMember
                ? t(
                    'Promote {member} to primary? The current primary steps down and becomes a secondary. Writes wait until the election completes.',
                  ).replace(
                    '{member}',
                    getMemberLabel(
                      selectedMember,
                      failoverTargets.indexOf(selectedMember) + 1,
                      t,
                    ),
                  )
                : t(
                    'Promote the selected secondary to primary? The current primary steps down and becomes a secondary.',
                  )}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter className="px-6 py-4 border-t border-border bg-muted/30 flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <AlertDialogCancel disabled={failoverMutation.isPending}>
              {t('Cancel')}
            </AlertDialogCancel>
            <Button
              variant="destructive"
              disabled={failoverMutation.isPending || !selectedMember}
              onClick={handlePromote}
            >
              {t('Promote to primary')}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
