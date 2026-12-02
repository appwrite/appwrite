import { Bell, Mail, Phone } from 'lucide-react'
import { MessagingProviderIcon } from '@/components/global/shared/MessagingProviderIcon'
import { USAGE_CHART_FADE_IN_CLASS_NAME } from '@/lib/usage/usage-chart-loading'
import {
  MESSAGING_DELIVERED_COLOR,
  MESSAGING_FAILED_COLOR,
  formatMessagingCountValue,
  formatMessagingDeliveryRate,
  getMessagingDeliveryRate,
  type MessagingChannel,
  type MessagingDeliveryRow,
} from '@/lib/usage/messaging-usage'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const CHANNEL_ICONS: Record<MessagingChannel, typeof Mail> = {
  email: Mail,
  sms: Phone,
  push: Bell,
}

// Sized by the card, not the window: in a narrow card the rate bar gives its
// room to the name.
const GRID_CLASS =
  'grid grid-cols-[minmax(0,1fr)_52px_52px_56px] items-center gap-3 @lg:grid-cols-[minmax(0,1fr)_64px_64px_128px]'

const HEAD_CLASS =
  'text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

function RowIcon({ row }: { row: MessagingDeliveryRow }) {
  const Icon = CHANNEL_ICONS[row.channel]
  return (
    <span
      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40"
      aria-hidden
    >
      {row.provider ? (
        <MessagingProviderIcon
          serviceKey={row.provider}
          providerType={row.channel}
          className="h-4 w-4"
        />
      ) : (
        <Icon className="h-3.5 w-3.5 text-muted-foreground" />
      )}
    </span>
  )
}

function RateBar({ rate, failed }: { rate: number | null; failed: number }) {
  return (
    <span
      className="hidden h-1.5 w-14 shrink-0 overflow-hidden rounded-full @lg:block"
      style={{
        // What did not get through shows as the rest of the track.
        backgroundColor:
          failed > 0
            ? `color-mix(in oklab, ${MESSAGING_FAILED_COLOR} 45%, transparent)`
            : 'var(--muted)',
      }}
      aria-hidden
    >
      <span
        className="block h-full rounded-full"
        style={{
          width: `${rate ?? 0}%`,
          backgroundColor: MESSAGING_DELIVERED_COLOR,
        }}
      />
    </span>
  )
}

/**
 * Sent, failed and delivery rate per channel or provider service, as rows
 * under a column header. Fills the card body it sits in.
 */
export function DeliveryBreakdown({
  rows,
  kind,
  loading,
  errorTitle,
  emptyTitle,
  inset = 'px-6',
}: {
  rows: MessagingDeliveryRow[]
  kind: 'channel' | 'provider'
  loading: boolean
  /** Set when the totals failed to load, so a failure never reads as no activity. */
  errorTitle?: string
  emptyTitle: string
  /** Horizontal padding, matched to the card's title. */
  inset?: 'px-4' | 'px-6'
}) {
  const t = useT()

  const header = (
    <div className={cn(GRID_CLASS, inset, 'py-2.5')}>
      <span className={HEAD_CLASS}>
        {kind === 'channel' ? t('Channel') : t('Provider')}
      </span>
      <span className={cn(HEAD_CLASS, 'text-end')}>{t('Sent')}</span>
      <span className={cn(HEAD_CLASS, 'text-end')}>{t('Failed')}</span>
      <span className={cn(HEAD_CLASS, 'text-end')}>{t('Rate')}</span>
    </div>
  )

  if (loading) {
    return (
      <div
        className="@container"
        aria-busy="true"
        aria-label={t('Loading breakdown')}
      >
        {header}
        {Array.from({ length: 3 }).map((_, index) => (
          <div
            key={index}
            className={cn(GRID_CLASS, inset, 'border-t border-border py-3')}
          >
            <span className="flex items-center gap-3">
              <span className="h-7 w-7 shrink-0 animate-pulse rounded-md bg-muted" />
              <span className="h-3 w-24 animate-pulse rounded bg-muted" />
            </span>
            <span className="ms-auto h-3 w-8 animate-pulse rounded bg-muted" />
            <span className="ms-auto h-3 w-8 animate-pulse rounded bg-muted" />
            <span className="ms-auto h-3 w-12 animate-pulse rounded bg-muted" />
          </div>
        ))}
      </div>
    )
  }

  if (errorTitle || rows.length === 0) {
    return (
      <div
        className={cn(
          'flex min-h-[168px] flex-1 items-center justify-center py-8 text-center',
          inset,
        )}
      >
        <p className="text-[12px] text-muted-foreground">
          {errorTitle ?? emptyTitle}
        </p>
      </div>
    )
  }

  return (
    <div className={cn('@container', USAGE_CHART_FADE_IN_CLASS_NAME)}>
      {header}
      {rows.map((row) => {
        const rate = getMessagingDeliveryRate(row.sent, row.failed)
        const label = row.provider ? row.label : t(row.label)
        return (
          <div
            key={row.id}
            className={cn(GRID_CLASS, inset, 'border-t border-border py-3')}
          >
            <span className="flex min-w-0 items-center gap-3">
              <RowIcon row={row} />
              <span
                className="truncate text-[13px] font-medium text-foreground"
                title={label}
              >
                {label}
              </span>
            </span>
            <span className="text-end text-[13px] tabular-nums text-foreground">
              {formatMessagingCountValue(row.sent)}
            </span>
            <span
              className={cn(
                'text-end text-[13px] tabular-nums',
                row.failed > 0 ? 'text-foreground' : 'text-muted-foreground',
              )}
            >
              {formatMessagingCountValue(row.failed)}
            </span>
            <span className="flex items-center justify-end gap-2">
              <span className="text-[12px] tabular-nums text-muted-foreground">
                {formatMessagingDeliveryRate(rate)}
              </span>
              <RateBar rate={rate} failed={row.failed} />
            </span>
          </div>
        )
      })}
    </div>
  )
}
