import { useNavigate } from '@tanstack/react-router'
import { useQueries } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { Bell, Hash, Mail, Phone, User } from 'lucide-react'
import { CopyableId } from '@/components/global/shared/CopyableId'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  messageRecipientUserQueryOptions,
  topicQueryOptions,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { formatMessagingCountValue } from '@/lib/usage/messaging-usage'

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold uppercase tracking-wider text-muted-foreground'

type Recipient = {
  key: string
  kind: 'topic' | 'user' | 'target'
  id: string
  name: string
  detail: string
  /** The user page a target belongs to, or the topic or user itself. */
  link?: { to: string; params: Record<string, string> }
}

const CHANNEL_ICONS = { email: Mail, sms: Phone, push: Bell } as const

function channelIcon(providerType: string | undefined) {
  return CHANNEL_ICONS[providerType as keyof typeof CHANNEL_ICONS] ?? Mail
}

function countLabel(count: number, one: string, many: string) {
  return count === 1
    ? one
    : many.replace('{count}', formatMessagingCountValue(count))
}

/** A push target is named after its device; otherwise its address is its name. */
function targetName(target: Models.Target) {
  return target.providerType === 'push'
    ? target.name && target.name !== target.identifier
      ? target.name
      : null
    : target.identifier
}

/**
 * Everyone a message was addressed to, topics, users and single targets, in
 * one table, each a link to its own page.
 */
export function MessageRecipientsCard({
  projectId,
  message,
  targetsById,
}: {
  projectId: string
  message: Models.Message
  targetsById: Record<string, Models.Target | undefined>
}) {
  const t = useT()
  const navigate = useNavigate()
  const channel = message.providerType

  // The route prefetches these on navigation; a direct load fetches them here.
  const topicIds = message.topics ?? []
  const userIds = [
    ...new Set([
      ...(message.users ?? []),
      ...(message.targets ?? []).flatMap((id) => targetsById[id]?.userId ?? []),
    ]),
  ]
  const topicsById = Object.fromEntries(
    useQueries({
      queries: topicIds.map((id) => topicQueryOptions(projectId, id)),
    }).map((query, index) => [topicIds[index], query.data]),
  ) as Record<string, Models.Topic | undefined>
  const usersById = Object.fromEntries(
    useQueries({
      queries: userIds.map((id) =>
        messageRecipientUserQueryOptions(projectId, id),
      ),
    }).map((query, index) => [userIds[index], query.data]),
  ) as Record<string, Models.User | null | undefined>

  const subscribers = (topic: Models.Topic) =>
    channel === 'email'
      ? topic.emailTotal
      : channel === 'sms'
        ? topic.smsTotal
        : topic.pushTotal

  const recipients: Recipient[] = [
    ...(message.topics ?? []).map((id): Recipient => {
      const topic = topicsById[id]
      return {
        key: `topic-${id}`,
        kind: 'topic',
        id,
        name: topic?.name || t('Topic not found'),
        detail: topic
          ? countLabel(
              subscribers(topic) ?? 0,
              t('1 subscriber'),
              t('{count} subscribers'),
            )
          : '-',
        link: {
          to: '/projects/$projectId/messaging/topics/$topicId',
          params: { projectId, topicId: id },
        },
      }
    }),
    ...(message.users ?? []).map((id): Recipient => {
      const user = usersById[id]
      return {
        key: `user-${id}`,
        kind: 'user',
        id,
        name: user?.name || user?.email || user?.phone || id,
        // A user gets the message on every target they have on its channel.
        detail: user
          ? countLabel(
              (user.targets ?? []).filter(
                (target) => target.providerType === channel,
              ).length,
              t('1 target'),
              t('{count} targets'),
            )
          : '-',
        link: {
          to: '/projects/$projectId/auth/users/$userId',
          params: { projectId, userId: id },
        },
      }
    }),
    ...(message.targets ?? []).map((id): Recipient => {
      const target = targetsById[id]
      const user = target?.userId ? usersById[target.userId] : undefined
      return {
        key: `target-${id}`,
        kind: 'target',
        id,
        name: (target && targetName(target)) || t('Push device'),
        detail: user?.name || user?.email || target?.userId || '-',
        link: target?.userId
          ? {
              to: '/projects/$projectId/auth/users/$userId',
              params: { projectId, userId: target.userId },
            }
          : undefined,
      }
    }),
  ]

  const counts = [
    message.topics?.length
      ? countLabel(message.topics.length, t('1 topic'), t('{count} topics'))
      : null,
    message.users?.length
      ? countLabel(message.users.length, t('1 user'), t('{count} users'))
      : null,
    message.targets?.length
      ? countLabel(message.targets.length, t('1 target'), t('{count} targets'))
      : null,
  ].filter(Boolean)

  const kindLabel = {
    topic: t('Topic'),
    user: t('User'),
    target: t('Target'),
  }

  return (
    <div className="overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex h-16 items-center px-6">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {t('Recipients')}
          </h3>
          <p className="truncate text-[12px] leading-4 text-muted-foreground">
            {counts.length > 0 ? counts.join(', ') : t('No recipients')}
          </p>
        </div>
      </div>
      <div className="border-t border-border" />
      {recipients.length === 0 ? (
        <p className="px-6 py-10 text-center text-[13px] text-muted-foreground">
          {t('This message has no topics, users or targets.')}
        </p>
      ) : (
        // Fixed columns, so names arriving after the first paint move nothing.
        <Table className="table-fixed">
          <TableHeader>
            <TableRow className="border-b border-border hover:bg-transparent">
              <TableHead className={`${HEAD_CLASS} ps-6`}>
                {t('Recipient')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} w-[120px]`}>
                {t('Type')}
              </TableHead>
              <TableHead className={`${HEAD_CLASS} w-[32%] pe-6`}>
                {t('Details')}
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {recipients.map((recipient) => {
              const Icon =
                recipient.kind === 'topic'
                  ? Hash
                  : recipient.kind === 'user'
                    ? User
                    : channelIcon(targetsById[recipient.id]?.providerType)
              const link = recipient.link
              return (
                <TableRow
                  key={recipient.key}
                  className={
                    link ? 'cursor-pointer border-border' : 'border-border'
                  }
                  onClick={(event) => {
                    // The ID's copy button stays a copy, not a navigation.
                    if ((event.target as HTMLElement).closest('button')) return
                    if (link) void navigate(link)
                  }}
                >
                  <TableCell className="py-3 pe-4 ps-6">
                    <div className="flex min-w-0 items-center gap-3">
                      <span
                        className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-muted/40"
                        aria-hidden
                      >
                        <Icon className="h-4 w-4 text-muted-foreground" />
                      </span>
                      <div className="min-w-0">
                        <p
                          className="max-w-[420px] truncate text-[13px] font-medium text-foreground"
                          title={recipient.name}
                        >
                          {recipient.name}
                        </p>
                        <div className="mt-0.5">
                          <CopyableId id={recipient.id} size="xs" />
                        </div>
                      </div>
                    </div>
                  </TableCell>
                  <TableCell className="px-4 py-3 text-[13px] text-muted-foreground">
                    {kindLabel[recipient.kind]}
                  </TableCell>
                  <TableCell className="py-3 pe-6 ps-4">
                    <span
                      className="block max-w-[320px] truncate text-[13px] text-muted-foreground"
                      title={recipient.detail}
                    >
                      {recipient.detail}
                    </span>
                  </TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      )}
    </div>
  )
}
