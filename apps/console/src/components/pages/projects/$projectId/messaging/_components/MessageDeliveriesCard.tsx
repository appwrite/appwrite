import { Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { ChartSeriesDot } from '@/components/global/shared/ChartSeriesDot'
import { formatLocalizedDate, getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import { getUsageCategoryLinkProps } from '@/lib/usage/usage-breakdown-links'
import {
  MESSAGING_DELIVERED_COLOR,
  MESSAGING_FAILED_COLOR,
  MESSAGING_MESSAGE_RESOURCE_TYPE,
  formatMessagingCountTotal,
  type MessageDeliveryPoint,
  type MessageDeliveryTotals,
  type MessageDeliveryWindow,
} from '@/lib/usage/messaging-usage'
import { DeliveryBreakdown } from './DeliveryBreakdown'
import { MessageDeliveriesChart } from './MessageDeliveriesChart'

const BUCKET_LABELS: Record<UsageChartInterval, string> = {
  '1m': 'Per minute',
  '15m': 'Per 15 minutes',
  '1h': 'Per hour',
  '1d': 'Per day',
}

/**
 * Every state of the card's body has this height, and the provider list
 * scrolls inside it, so nothing below moves as the numbers arrive.
 */
const BODY_HEIGHT = 'h-[236px]'

/**
 * When a message went out and how much of it got through: deliveries per
 * bucket around the send, the totals, and the provider services it went
 * through.
 */
export function MessageDeliveriesCard({
  projectId,
  messageId,
  window,
  points,
  totals,
  loading,
  error,
  expiredDays,
  emptyLabel,
}: {
  projectId: string
  messageId: string
  window: MessageDeliveryWindow
  points: readonly MessageDeliveryPoint[]
  totals: MessageDeliveryTotals | undefined
  loading: boolean
  error: boolean
  /** Set when the send is older than the plan keeps usage for. */
  expiredDays?: number
  emptyLabel: string
}) {
  const t = useT()
  const subtitle = `${t('{from} to {to}')
    .replace('{from}', formatLocalizedDate(window.from, 'MMM d, HH:mm'))
    .replace(
      '{to}',
      formatLocalizedDate(window.to, 'HH:mm'),
    )} · ${t(BUCKET_LABELS[window.interval])}`
  const providers = totals?.providers ?? []

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex min-h-16 flex-wrap items-center justify-between gap-x-6 gap-y-2 px-6 py-3">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {t('Deliveries')}
          </h3>
          <p className="truncate text-[12px] leading-4 text-muted-foreground">
            {expiredDays ? t('Past usage retention') : subtitle}
          </p>
        </div>
        {!expiredDays && !error && (
          <div className="flex items-center gap-5">
            <LegendTotal
              color={MESSAGING_DELIVERED_COLOR}
              label={t('Delivered')}
              value={totals?.sent}
            />
            <LegendTotal
              color={MESSAGING_FAILED_COLOR}
              label={t('Failed')}
              value={totals?.failed}
            />
          </div>
        )}
      </div>
      <div className="border-t border-border" />
      {expiredDays || error ? (
        <div
          className={`flex items-center justify-center px-6 text-center ${BODY_HEIGHT}`}
        >
          <p className="text-[13px] text-muted-foreground">
            {expiredDays
              ? t(
                  'This message was sent more than {days} days ago, longer than your plan keeps usage.',
                ).replace('{days}', expiredDays.toLocaleString(getIntlLocale()))
              : t("Couldn't load deliveries")}
          </p>
        </div>
      ) : (
        // The providers sit beside the chart on wide screens, under it on
        // narrow ones; either way at a fixed height.
        <div className="grid xl:grid-cols-[minmax(0,1fr)_480px]">
          <div className={`px-6 pb-4 pt-5 ${BODY_HEIGHT}`}>
            <MessageDeliveriesChart
              points={points}
              interval={window.interval}
              loading={loading}
              emptyLabel={emptyLabel}
            />
          </div>
          <div
            className={`flex flex-col overflow-y-auto border-t border-border xl:border-s xl:border-t-0 ${BODY_HEIGHT}`}
          >
            <DeliveryBreakdown
              kind="provider"
              rows={providers}
              loading={!totals}
              emptyTitle={t('No provider data')}
            />
          </div>
        </div>
      )}
      <div className="flex h-[68px] items-center justify-end border-t border-border bg-muted/30 px-6">
        <Button size="sm" variant="outline" className="h-9 text-[13px]" asChild>
          <Link
            {...getUsageCategoryLinkProps(projectId, 'messaging', [
              { dimension: 'resourceId', value: messageId },
              {
                dimension: 'resourceType',
                value: MESSAGING_MESSAGE_RESOURCE_TYPE,
              },
            ])}
          >
            {t('View usage')}
          </Link>
        </Button>
      </div>
    </div>
  )
}

function LegendTotal({
  color,
  label,
  value,
}: {
  color: string
  label: string
  value: number | undefined
}) {
  return (
    <div className="flex items-center gap-2">
      <ChartSeriesDot color={color} />
      <span className="text-[12px] text-muted-foreground">{label}</span>
      {/* Room for the number from the start, so the legend never slides. */}
      <span className="inline-flex h-5 min-w-10 items-center text-[13px] font-semibold tabular-nums text-foreground">
        {value === undefined ? (
          <Skeleton className="h-4 w-8" />
        ) : (
          formatMessagingCountTotal(value)
        )}
      </span>
    </div>
  )
}
