import { useMemo, useState } from 'react'
import { Link } from '@tanstack/react-router'
import { Search } from 'lucide-react'
import type { Models } from '@appwrite.io/console'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { cn } from '@/lib/utils'
import { useT } from '@/lib/i18n/translate'
import { BreakdownMessage, BreakdownSkeleton } from './BreakdownPanel'
import { formatNumber, formatPercent } from './format'

/** Receipts and opens of one message in the range, joined on its ID. */
export type PushMessage = {
  messageId: string
  received: number
  opened: number
}

export const PUSH_MESSAGE_SORTS = ['newest', 'opened'] as const
export type PushMessageSort = (typeof PUSH_MESSAGE_SORTS)[number]

/**
 * Opens as a share of the devices a push reached. Devices often don't report
 * a receipt (iOS, or Android while the app isn't running), but every open
 * proves one, and Messaging's delivered count is the fuller reach when known,
 * so the rate never goes past 100%. Opens with no receipt or delivery
 * reported have no reach to measure against.
 */
export function openRate(received: number, opened: number, delivered = 0) {
  if (received + delivered === 0) return null
  return opened / Math.max(received, opened, delivered)
}

/** When Messaging sent a message: delivered, else scheduled, else created. */
function sentAt(message: Models.Message) {
  return message.deliveredAt || message.scheduledAt || message.$createdAt
}

/**
 * Newest first by when Messaging sent them, with pushes from other senders
 * (no send time) after, by opens. Or by opens, then receipts.
 */
export function sortPushMessages(
  messages: PushMessage[],
  sort: PushMessageSort,
  docs: Map<string, Models.Message> | undefined,
) {
  const byOpens = (a: PushMessage, b: PushMessage) =>
    b.opened - a.opened || b.received - a.received
  if (sort === 'opened') return [...messages].sort(byOpens)
  const time = (row: PushMessage) => {
    const message = docs?.get(row.messageId)
    return message ? Date.parse(sentAt(message)) || 0 : -1
  }
  return [...messages].sort((a, b) => time(b) - time(a) || byOpens(a, b))
}

/** Newest or most opened, as a two-button switch. */
export function PushMessageSortToggle({
  value,
  onValueChange,
}: {
  value: PushMessageSort
  onValueChange: (sort: PushMessageSort) => void
}) {
  const t = useT()
  return (
    <ToggleGroup
      type="single"
      variant="outline"
      value={value}
      onValueChange={(next) => {
        if (next === 'newest' || next === 'opened') onValueChange(next)
      }}
      className="h-7 shrink-0 gap-0"
      aria-label={t('Sort messages')}
    >
      {PUSH_MESSAGE_SORTS.map((sort, index) => (
        <ToggleGroupItem
          key={sort}
          value={sort}
          className={cn(
            'h-7 min-w-[4.5rem] px-2 text-[11px] font-medium text-muted-foreground shadow-none data-[state=on]:bg-secondary data-[state=on]:text-secondary-foreground',
            '!rounded-none',
            index === 0 ? '!rounded-s-md' : '!rounded-e-md !border-s-0',
          )}
        >
          {sort === 'newest' ? t('Newest') : t('Most opened')}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

const COLUMNS = 'grid grid-cols-[minmax(0,1fr)_repeat(3,56px)] gap-2'

/** Column labels over the rows. */
export function PushMessageColumns({ className }: { className?: string }) {
  const t = useT()
  return (
    <div
      className={cn(
        COLUMNS,
        'text-[10px] font-semibold uppercase tracking-wider text-muted-foreground',
        className,
      )}
    >
      <span>{t('Message')}</span>
      <span className="text-end">{t('Received')}</span>
      <span className="text-end">{t('Opened')}</span>
      <span className="text-end">{t('Rate')}</span>
    </div>
  )
}

/**
 * One message: its push title (or ID, for pushes not sent by Messaging), the
 * devices that received and opened it, and the open rate. Messaging messages
 * link to their page and show how many devices Messaging delivered to, and
 * when it sent them.
 */
export function PushMessageRow({
  projectId,
  row,
  message,
}: {
  projectId: string
  row: PushMessage
  message: Models.Message | undefined
}) {
  const t = useT()
  const title = (message?.data as { title?: string } | undefined)?.title
  const label = title || row.messageId
  const rate = openRate(row.received, row.opened, message?.deliveredTotal)
  const cells = (
    <>
      <span className="min-w-0">
        <span
          className={cn(
            'block truncate text-[12px] text-foreground',
            !title && 'font-mono text-[11px]',
          )}
          title={label}
        >
          {label}
        </span>
        {message ? (
          <span className="flex min-w-0 items-center gap-1 text-[10px] text-muted-foreground">
            <span className="truncate">
              {t('{count} delivered').replace(
                '{count}',
                formatNumber(message.deliveredTotal),
              )}
            </span>
            <span aria-hidden>·</span>
            <DateTooltip date={sentAt(message)} className="shrink-0" />
          </span>
        ) : null}
      </span>
      <span className="text-end text-[12px] tabular-nums text-muted-foreground">
        {formatNumber(row.received)}
      </span>
      <span className="text-end text-[12px] font-medium tabular-nums text-foreground">
        {formatNumber(row.opened)}
      </span>
      <span className="text-end text-[12px] tabular-nums text-muted-foreground">
        {rate === null ? '—' : formatPercent(rate * 100)}
      </span>
    </>
  )
  const className = cn(COLUMNS, 'min-h-7 items-center rounded-md px-1.5 py-1')
  return message ? (
    <Link
      to="/projects/$projectId/messaging/$messageId"
      params={{ projectId, messageId: row.messageId }}
      className={cn(
        className,
        'transition-colors hover:bg-accent/50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring',
      )}
      title={t('View message')}
    >
      {cells}
    </Link>
  ) : (
    <div className={className}>{cells}</div>
  )
}

/**
 * Every message with pushes in the range, in a modal: the card's sort, and a
 * filter by title or ID. The rows are already loaded by the card.
 */
export function PushMessagesDialog({
  open,
  onOpenChange,
  projectId,
  messages,
  docs,
  loading,
  sort,
  onSortChange,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  /** Already sorted. */
  messages: PushMessage[]
  docs: Map<string, Models.Message> | undefined
  loading: boolean
  sort: PushMessageSort
  onSortChange: (sort: PushMessageSort) => void
}) {
  const t = useT()
  const [filter, setFilter] = useState('')

  const filtered = useMemo(() => {
    const query = filter.trim().toLowerCase()
    if (!query) return messages
    return messages.filter((row) => {
      const title = (docs?.get(row.messageId)?.data as { title?: string })
        ?.title
      return (
        row.messageId.toLowerCase().includes(query) ||
        !!title?.toLowerCase().includes(query)
      )
    })
  }, [messages, docs, filter])

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      {/* Fixed size: sorting or filtering never resizes the modal. */}
      <DialogContent
        className="flex h-[min(85dvh,820px)] flex-col gap-0 overflow-hidden p-0 sm:max-w-3xl"
        disableAutoFocus
      >
        <DialogHeader className="border-b border-border px-5 pb-3 pt-5 text-start">
          <DialogTitle className="text-[15px]">
            {t('Push notifications')}
          </DialogTitle>
          <DialogDescription className="text-[12px]">
            {t('Messages with pushes in this range')}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-col gap-3 border-b border-border px-5 py-3 sm:flex-row sm:items-center sm:justify-between">
          <PushMessageSortToggle value={sort} onValueChange={onSortChange} />
          <div className="relative sm:w-56">
            <Search className="pointer-events-none absolute start-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
              placeholder={t('Filter messages...')}
              className="h-8 ps-8 text-[12px]"
            />
          </div>
        </div>

        {/* Inset to line up with the rows' own padding. */}
        <PushMessageColumns className="px-[26px] pt-3" />

        <div className="min-h-0 flex-1 overflow-y-auto px-5 py-2">
          {loading ? (
            <BreakdownSkeleton rows={14} />
          ) : filtered.length === 0 ? (
            <div className="h-full">
              <BreakdownMessage>
                {filter
                  ? t('No messages match this filter')
                  : t('No pushes with a message ID in this range')}
              </BreakdownMessage>
            </div>
          ) : (
            <div className="space-y-0.5">
              {filtered.map((row) => (
                <PushMessageRow
                  key={row.messageId}
                  projectId={projectId}
                  row={row}
                  message={docs?.get(row.messageId)}
                />
              ))}
            </div>
          )}
        </div>

        <div className="border-t border-border px-5 py-3 text-[11px] text-muted-foreground">
          {filtered.length === 1
            ? t('1 message')
            : t('{count} messages').replace('{count}', String(filtered.length))}
        </div>
      </DialogContent>
    </Dialog>
  )
}
