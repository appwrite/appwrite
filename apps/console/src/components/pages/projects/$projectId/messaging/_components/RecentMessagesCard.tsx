import { Link, useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import { Bell, Mail, MessageSquare, Phone } from 'lucide-react'
import { Button } from '@/components/ui/button'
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
import { formatMessagingCountValue } from '@/lib/usage/messaging-usage'
import { useT } from '@/lib/i18n/translate'
import { MessagePreview } from './MessagePreview'
import { MessageProviders } from './MessageProviders'
import { MessageStatusBadge } from './MessageStatusBadge'
import { MessagingCreateControls } from './MessagingCreateControls'
import { MessagingEmptyState } from './MessagingEmptyState'

export const OVERVIEW_MESSAGES_LIMIT = 5

const HEAD_CLASS =
  'py-2.5 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

function ChannelIcon({ providerType }: { providerType: string }) {
  const Icon =
    providerType === 'email'
      ? Mail
      : providerType === 'sms'
        ? Phone
        : providerType === 'push'
          ? Bell
          : MessageSquare
  return (
    <span
      className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40"
      aria-hidden
    >
      <Icon className="h-4 w-4 text-muted-foreground" />
    </span>
  )
}

export function RecentMessagesCard({
  projectId,
  messages,
  totalLabel,
  createDisabled,
  createDisabledTooltip,
}: {
  projectId: string
  /** Newest first. */
  messages: Models.Message[]
  totalLabel: string
  createDisabled: boolean
  createDisabledTooltip?: string
}) {
  const t = useT()
  const navigate = useNavigate()
  const visible = messages.slice(0, OVERVIEW_MESSAGES_LIMIT)

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex h-16 items-center justify-between gap-3 px-6">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {t('Recent messages')}
          </h3>
          <p className="h-4 truncate text-[12px] leading-4 text-muted-foreground">
            {visible.length > 0
              ? `${totalLabel} ${t('messages')}`
              : t('No messages yet')}
          </p>
        </div>
        {visible.length > 0 ? (
          <MessagingCreateControls
            projectId={projectId}
            activeTab="messages"
            disabled={createDisabled}
            disabledTooltip={createDisabledTooltip}
            layout="inline"
          />
        ) : null}
      </div>
      <div className="border-t border-border" />
      {visible.length > 0 ? (
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead className={`${HEAD_CLASS} pe-4 ps-6`}>
                {t('Message')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} px-4`}>
                {t('Status')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} px-4 text-end`}>
                {t('Delivered')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} px-4 text-end`}>
                {t('Delivered at')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} pe-6 ps-4 text-end`}>
                {t('Created')}
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {visible.map((message) => (
              <TableRow
                key={message.$id}
                className="cursor-pointer border-border"
                onClick={(event) => {
                  // The ID's copy button stays a copy, not a navigation.
                  if ((event.target as HTMLElement).closest('button')) return
                  void navigate({
                    to: '/projects/$projectId/messaging/$messageId',
                    params: { projectId, messageId: message.$id },
                  })
                }}
              >
                <TableCell className="py-3 pe-4 ps-6">
                  <div className="flex min-w-0 items-center gap-3">
                    <ChannelIcon providerType={message.providerType} />
                    <div className="min-w-0">
                      <p className="max-w-[420px] truncate text-[13px] font-medium text-foreground">
                        <MessagePreview message={message} />
                      </p>
                      <div className="mt-0.5 flex items-center gap-2">
                        <CopyableId id={message.$id} size="xs" />
                        <MessageProviders message={message} />
                      </div>
                    </div>
                  </div>
                </TableCell>
                <TableCell className="px-4 py-3">
                  <MessageStatusBadge status={message.status} />
                </TableCell>
                <TableCell className="px-4 py-3 text-end">
                  <span className="text-[13px] tabular-nums text-foreground">
                    {message.status === 'sent' ||
                    message.status === 'failed' ||
                    message.deliveredTotal > 0
                      ? formatMessagingCountValue(message.deliveredTotal)
                      : '-'}
                  </span>
                </TableCell>
                <TableCell className="px-4 py-3 text-end">
                  {message.deliveredAt ? (
                    <DateTooltip
                      date={message.deliveredAt}
                      className="text-[12px] text-muted-foreground"
                    />
                  ) : message.scheduledAt ? (
                    <span className="text-[12px] text-muted-foreground">
                      {t('Scheduled')}{' '}
                      <DateTooltip
                        date={message.scheduledAt}
                        className="text-[12px] text-muted-foreground"
                      />
                    </span>
                  ) : (
                    <span className="text-[12px] text-muted-foreground">-</span>
                  )}
                </TableCell>
                <TableCell className="py-3 pe-6 ps-4 text-end">
                  <DateTooltip
                    date={message.$createdAt}
                    className="text-[12px] text-muted-foreground"
                  />
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      ) : (
        <div className="px-6">
          <MessagingEmptyState
            projectId={projectId}
            tab="messages"
            createDisabled={createDisabled}
            createDisabledTooltip={createDisabledTooltip}
            variant="card"
          />
        </div>
      )}
      {visible.length > 0 ? (
        // Same footer as the overview's other cards.
        <div className="flex h-[68px] items-center justify-end border-t border-border bg-muted/30 px-6">
          <Button
            size="sm"
            variant="outline"
            className="h-9 text-[13px]"
            asChild
          >
            <Link
              to="/projects/$projectId/messaging/messages"
              params={{ projectId }}
            >
              {t('View all')}
            </Link>
          </Button>
        </div>
      ) : null}
    </div>
  )
}
