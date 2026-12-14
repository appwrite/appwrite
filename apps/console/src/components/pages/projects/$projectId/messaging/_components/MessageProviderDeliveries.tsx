import type { ReactElement } from 'react'
import { MessagingProviderIcon } from '@/components/global/shared/MessagingProviderIcon'
import {
  HoverCard,
  HoverCardContent,
  HoverCardTrigger,
} from '@/components/ui/hover-card'
import { useT } from '@/lib/i18n/translate'
import {
  formatMessagingCountValue,
  type MessagingDeliveryRow,
} from '@/lib/usage/messaging-usage'
import { cn } from '@/lib/utils'

const GRID_CLASS =
  'grid grid-cols-[minmax(0,1fr)_56px_56px] items-center gap-3 px-4'

const HEAD_CLASS =
  'text-[11px] font-semibold uppercase tracking-wider text-muted-foreground'

/**
 * A push message's sent and failed recipients per provider service, on hover
 * over `children`. Provider logos and names rather than Apple or Android:
 * FCM and Appwrite push each reach both platforms.
 */
export function MessageProviderDeliveries({
  rows,
  loading,
  children,
}: {
  rows: MessagingDeliveryRow[] | undefined
  loading: boolean
  children: ReactElement
}) {
  const t = useT()

  return (
    <HoverCard openDelay={200} closeDelay={100}>
      <HoverCardTrigger asChild>{children}</HoverCardTrigger>
      <HoverCardContent
        align="start"
        className="w-96 overflow-hidden rounded-xl p-0 shadow-lg"
      >
        <div className="px-4 pt-3 pb-2 text-[13px] font-semibold text-foreground">
          {t('Deliveries')}
        </div>
        {loading ? (
          <div aria-busy="true" className="pb-1">
            {Array.from({ length: 2 }).map((_, index) => (
              <div
                key={index}
                className={cn(GRID_CLASS, 'border-t border-border py-2.5')}
              >
                <span className="flex items-center gap-2">
                  <span className="h-4 w-4 shrink-0 animate-pulse rounded bg-muted" />
                  <span className="h-3 w-24 animate-pulse rounded bg-muted" />
                </span>
                <span className="ms-auto h-3 w-8 animate-pulse rounded bg-muted" />
                <span className="ms-auto h-3 w-8 animate-pulse rounded bg-muted" />
              </div>
            ))}
          </div>
        ) : !rows || rows.length === 0 ? (
          <p className="border-t border-border px-4 py-3 text-[12px] text-muted-foreground">
            {t('No deliveries recorded for this message')}
          </p>
        ) : (
          <div className="pb-1">
            <div className={cn(GRID_CLASS, 'border-t border-border py-2')}>
              <span className={HEAD_CLASS}>{t('Provider')}</span>
              <span className={cn(HEAD_CLASS, 'text-end')}>{t('Sent')}</span>
              <span className={cn(HEAD_CLASS, 'text-end')}>{t('Failed')}</span>
            </div>
            {rows.map((row) => (
              <div
                key={row.id}
                className={cn(GRID_CLASS, 'border-t border-border py-2.5')}
              >
                <span className="flex min-w-0 items-center gap-2">
                  <span aria-hidden className="inline-flex shrink-0">
                    <MessagingProviderIcon
                      serviceKey={row.provider}
                      providerName={row.label}
                      providerType={row.channel}
                      className="h-4 w-4"
                    />
                  </span>
                  <span
                    className="truncate text-[13px] font-medium text-foreground"
                    title={row.label}
                  >
                    {row.label}
                  </span>
                </span>
                <span className="text-end text-[13px] tabular-nums text-foreground">
                  {formatMessagingCountValue(row.sent)}
                </span>
                <span
                  className={cn(
                    'text-end text-[13px] tabular-nums',
                    row.failed > 0
                      ? 'text-foreground'
                      : 'text-muted-foreground',
                  )}
                >
                  {formatMessagingCountValue(row.failed)}
                </span>
              </div>
            ))}
          </div>
        )}
      </HoverCardContent>
    </HoverCard>
  )
}
