import { useMemo } from 'react'
import type { Models } from '@appwrite.io/console'
import {
  CircleAlert,
  CircleCheck,
  CircleDashed,
  Clock,
  Loader2,
  type LucideIcon,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { formatLocalizedDate } from '@/lib/i18n/date-format'
import {
  useOrganizationPlan,
  useOrganizationScopes,
  useProject,
  useProjectMessagingMessageDeliveries,
  useProjectMessagingMessageTotals,
} from '@/lib/react-query/hooks'
import { canSeeUsageNav } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { getUsageChartIntervalsForPlan } from '@/lib/usage/chart-interval'
import {
  getUsageLogRetentionDaysFromPlan,
  getUsageLogRetentionFloor,
  getUsageLogRetentionHoursFromPlan,
  hasFiniteUsageLogRetention,
} from '@/lib/usage/usage-log-retention'
import {
  formatMessagingCountTotal,
  formatMessagingDeliveryRate,
  getMessageDeliveryWindow,
  getMessagingDeliveryRate,
} from '@/lib/usage/messaging-usage'
import { cn } from '@/lib/utils'
import {
  OverviewStatTiles,
  type OverviewStatTile,
} from '../../shared/OverviewStatTiles'
import { MessageContentCard } from './MessageContentCard'
import { MessageDeliveriesCard } from './MessageDeliveriesCard'
import { MessageRecipientsCard } from './MessageRecipientsCard'

const STATUSES: Record<
  string,
  { label: string; icon: LucideIcon; tone: string; spin?: boolean }
> = {
  sent: {
    label: 'Sent',
    icon: CircleCheck,
    tone: 'text-emerald-600 dark:text-emerald-400',
  },
  failed: {
    label: 'Failed',
    icon: CircleAlert,
    tone: 'text-red-600 dark:text-red-400',
  },
  processing: {
    label: 'Sending',
    icon: Loader2,
    tone: 'text-blue-600 dark:text-blue-400',
    spin: true,
  },
  scheduled: {
    label: 'Scheduled',
    icon: Clock,
    tone: 'text-amber-600 dark:text-amber-400',
  },
}

const DATE_CLASS = 'text-[20px] font-semibold text-foreground'

/**
 * A message after it left the draft: where it stands, how its send went, what
 * it said and who it was for. Nothing here is a form, since none of it can
 * change any more.
 */
export function MessageOverview({
  projectId,
  message,
  targetsById,
  buckets,
  onReschedule,
  onCancelSchedule,
}: {
  projectId: string
  message: Models.Message
  targetsById: Record<string, Models.Target | undefined>
  buckets: readonly { $id: string; name: string }[]
  onReschedule: () => void
  onCancelSchedule: () => void
}) {
  const t = useT()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const { plan, isFetched: planFetched } = useOrganizationPlan(project?.teamId)
  const showUsage = features.usageStats && canSeeUsageNav(access, features)
  // Wait for the plan, which picks the finest bucket it allows.
  const planReady = !project?.teamId || planFetched
  const interval = getUsageChartIntervalsForPlan(plan)[0] ?? '1m'
  const retentionHours = getUsageLogRetentionHoursFromPlan(plan)

  const sending = message.status === 'processing'
  const scheduled = message.status === 'scheduled'
  const window = useMemo(
    () => getMessageDeliveryWindow(message, interval, Date.now()),
    // The window moves only when the send does.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [message.status, message.deliveredAt, interval],
  )
  const expired =
    !!window &&
    hasFiniteUsageLogRetention(plan) &&
    window.from.getTime() < getUsageLogRetentionFloor(retentionHours).getTime()
  const usageEnabled = showUsage && planReady && !!window && !expired

  const deliveriesQuery = useProjectMessagingMessageDeliveries(
    projectId,
    message.$id,
    window,
    { enabled: usageEnabled, sending },
  )
  const totalsQuery = useProjectMessagingMessageTotals(
    projectId,
    message,
    retentionHours,
    { enabled: usageEnabled, sending },
  )

  const failed = totalsQuery.data?.failed
  const rate =
    failed === undefined
      ? null
      : getMessagingDeliveryRate(message.deliveredTotal, failed)
  const usageLoading =
    usageEnabled && totalsQuery.isPending && !totalsQuery.isError
  const status = STATUSES[message.status] ?? {
    label: message.status,
    icon: CircleDashed,
    tone: 'text-muted-foreground',
  }
  const StatusIcon = status.icon
  const errors = message.deliveryErrors ?? []

  const tiles: OverviewStatTile[] = [
    {
      label: t('Status'),
      value: (
        <span className="inline-flex min-w-0 items-center gap-2">
          <StatusIcon
            aria-hidden
            className={cn(
              'h-[18px] w-[18px] shrink-0',
              status.tone,
              status.spin && 'animate-spin',
            )}
          />
          <span className="truncate">{t(status.label)}</span>
        </span>
      ),
    },
    ...(scheduled
      ? [
          {
            label: t('Scheduled for'),
            value: message.scheduledAt ? (
              <DateTooltip
                date={message.scheduledAt}
                live
                className={DATE_CLASS}
              />
            ) : (
              '-'
            ),
          },
        ]
      : [
          {
            label: t('Delivered'),
            hint: sending ? t('so far') : undefined,
            value: formatMessagingCountTotal(message.deliveredTotal),
          },
          ...(showUsage
            ? [
                {
                  label: t('Failed'),
                  value:
                    expired || totalsQuery.isError || !window
                      ? '-'
                      : formatMessagingCountTotal(failed ?? 0),
                  loading: usageLoading,
                },
                {
                  label: t('Delivery rate'),
                  value:
                    expired || totalsQuery.isError || !window
                      ? '-'
                      : formatMessagingDeliveryRate(rate),
                  loading: usageLoading,
                },
              ]
            : []),
          {
            label: message.deliveredAt ? t('Sent') : t('Updated'),
            value: (
              <DateTooltip
                date={message.deliveredAt || message.$updatedAt}
                live
                className={DATE_CLASS}
              />
            ),
          },
        ]),
  ]

  return (
    <div className="space-y-6">
      <OverviewStatTiles items={tiles} />

      {scheduled && (
        <div className="overflow-hidden rounded-xl border border-border bg-card/50">
          <div className="px-6 py-4">
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Scheduled delivery')}
            </h3>
            <p className="mt-2 text-[13px] text-muted-foreground">
              {message.scheduledAt
                ? t('This message goes out on {date}.').replace(
                    '{date}',
                    formatLocalizedDate(
                      new Date(message.scheduledAt),
                      'MMM d, yyyy, HH:mm',
                    ),
                  )
                : t('This message is scheduled.')}{' '}
              {t('Reschedule it, or cancel to turn it back into a draft.')}
            </p>
          </div>
          <div className="flex flex-wrap justify-end gap-2 border-t border-border bg-muted/30 px-6 py-4">
            <Button
              variant="outline"
              size="sm"
              className="h-9 text-[13px]"
              onClick={onCancelSchedule}
            >
              {t('Cancel scheduling')}
            </Button>
            <Button
              size="sm"
              className="h-9 text-[13px]"
              onClick={onReschedule}
            >
              {t('Reschedule')}
            </Button>
          </div>
        </div>
      )}

      {errors.length > 0 && (
        <div className="overflow-hidden rounded-xl border border-border bg-card/50">
          <div className="px-6 py-4">
            <h3 className="text-[15px] font-semibold text-foreground">
              {t('Delivery errors')}
            </h3>
            <p className="mt-2 text-[13px] text-muted-foreground">
              {t('What the providers returned for the deliveries that failed.')}
            </p>
          </div>
          <ul className="divide-y divide-border border-t border-border">
            {errors.map((error, index) => (
              <li key={index} className="flex items-start gap-3 px-6 py-3">
                <CircleAlert
                  aria-hidden
                  className="mt-0.5 h-4 w-4 shrink-0 text-red-600 dark:text-red-400"
                />
                <p className="min-w-0 break-words font-mono text-[12px] leading-5 text-foreground">
                  {error}
                </p>
              </li>
            ))}
          </ul>
        </div>
      )}

      {showUsage && window && (
        <MessageDeliveriesCard
          projectId={projectId}
          messageId={message.$id}
          window={window}
          points={deliveriesQuery.data ?? []}
          totals={totalsQuery.data}
          loading={
            !planReady ||
            (deliveriesQuery.isPending && !deliveriesQuery.isError)
          }
          error={deliveriesQuery.isError || totalsQuery.isError}
          expiredDays={
            expired ? getUsageLogRetentionDaysFromPlan(plan) : undefined
          }
          emptyLabel={
            sending
              ? t('Waiting for the first deliveries')
              : t('No deliveries recorded for this message')
          }
        />
      )}

      <MessageContentCard
        projectId={projectId}
        message={message}
        targetsById={targetsById}
        buckets={buckets}
      />

      <MessageRecipientsCard
        projectId={projectId}
        message={message}
        targetsById={targetsById}
      />
    </div>
  )
}
