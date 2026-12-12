import type { DateRange } from 'react-day-picker'
import type { Models } from '@appwrite.io/console'
import { formatCompactCount } from '@/lib/usage/format-metric'
import {
  fetchProjectUsageEventBreakdown,
  fetchProjectUsageMetricSeriesInWindow,
  fetchProjectUsageMetricTotals,
  fetchProjectUsageMetricTotalsByResource,
  fetchProjectUsageMetricsOverview,
  type FetchUsageOverviewOptions,
  type UsageBreakdownItem,
  type UsageChartInterval,
  type UsageChartPoint,
} from '@/lib/usage/usage-events-common'
import { buildUsageResourceFilterQueries } from '@/lib/usage/usage-resource-queries'
import { fetchProjectUsageGaugesChartOverview } from '@/lib/usage/usage-gauges-common'
import { DEFAULT_USAGE_CHART_INTERVAL } from '@/lib/usage/chart-interval'
import {
  DEFAULT_USAGE_LOG_RETENTION_HOURS,
  getUsageLogRetentionFloor,
} from '@/lib/usage/usage-log-retention'
import { hasFiniteLogRetentionHours } from '@/lib/date-range-retention'
import { OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT } from '@/lib/usage/breakdown-limits'

/**
 * The Messaging worker records every batch it sends with the recipients it
 * reached (`.sent`) and missed (`.failed`): across all channels, per channel
 * (`messages.{type}.*`) and per provider service (`messages.{type}.{provider}.*`).
 * Each event carries the message as its resource (`message`, message ID).
 */

/** Messages delivered across all channels (event counter). */
export const MESSAGING_MESSAGES_SENT_EVENT_METRIC = 'messages.sent' as const

/** Deliveries that failed across all channels (event counter). */
export const MESSAGING_MESSAGES_FAILED_EVENT_METRIC = 'messages.failed' as const

/** SMS messages delivered (event counter). */
export const MESSAGING_SMS_SENT_EVENT_METRIC = 'messages.sms.sent' as const

/** Messaging topics in the project (gauge snapshot). */
export const MESSAGING_TOPICS_GAUGE_METRIC = 'topics' as const

/** Email addresses, phone numbers and push devices messages can reach (gauge snapshot). */
export const MESSAGING_TARGETS_GAUGE_METRIC = 'targets' as const

export const MESSAGING_TOPICS_GAUGE_METRICS = [
  MESSAGING_TOPICS_GAUGE_METRIC,
] as const

export const MESSAGING_TARGETS_GAUGE_METRICS = [
  MESSAGING_TARGETS_GAUGE_METRIC,
] as const

/** Usage resource type the Messaging worker tags its events with. */
export const MESSAGING_MESSAGE_RESOURCE_TYPE = 'message' as const

export type MessagingChannel = 'email' | 'sms' | 'push'

export const MESSAGING_CHANNELS: readonly MessagingChannel[] = [
  'email',
  'sms',
  'push',
]

export const MESSAGING_CHANNEL_LABELS: Record<MessagingChannel, string> = {
  email: 'Email',
  sms: 'SMS',
  push: 'Push',
}

export type MessagingProviderService = {
  channel: MessagingChannel
  /** `Models.Provider.provider`, the service slug in the metric name. */
  provider: string
  name: string
}

/** Every provider service a project can connect, by channel. */
export const MESSAGING_PROVIDER_SERVICES: readonly MessagingProviderService[] =
  [
    { channel: 'email', provider: 'sendgrid', name: 'SendGrid' },
    { channel: 'email', provider: 'mailgun', name: 'Mailgun' },
    { channel: 'email', provider: 'resend', name: 'Resend' },
    { channel: 'email', provider: 'ses', name: 'Amazon SES' },
    { channel: 'email', provider: 'smtp', name: 'SMTP' },
    { channel: 'email', provider: 'bird', name: 'Bird' },
    { channel: 'sms', provider: 'twilio', name: 'Twilio' },
    { channel: 'sms', provider: 'vonage', name: 'Vonage' },
    { channel: 'sms', provider: 'msg91', name: 'MSG91' },
    { channel: 'sms', provider: 'telesign', name: 'Telesign' },
    { channel: 'sms', provider: 'textmagic', name: 'Textmagic' },
    { channel: 'sms', provider: 'bird', name: 'Bird' },
    { channel: 'push', provider: 'fcm', name: 'Firebase Cloud Messaging' },
    { channel: 'push', provider: 'apns', name: 'Apple Push Notifications' },
    { channel: 'push', provider: 'appwrite', name: 'Appwrite' },
  ]

export function messagingChannelMetric(
  channel: MessagingChannel,
  outcome: 'sent' | 'failed',
): string {
  return `messages.${channel}.${outcome}`
}

export function messagingProviderMetric(
  channel: MessagingChannel,
  provider: string,
  outcome: 'sent' | 'failed',
): string {
  return `messages.${channel}.${provider}.${outcome}`
}

export function isMessagingChannel(value: string): value is MessagingChannel {
  return (MESSAGING_CHANNELS as readonly string[]).includes(value)
}

export type MessagingUsageChartPoint = UsageChartPoint

export interface MessagingUsageChartOverview {
  changePercent: number
  chartPoints: MessagingUsageChartPoint[]
}

/** Delivered and failed recipients for one channel or provider service. */
export interface MessagingDeliveryRow {
  id: string
  channel: MessagingChannel
  /** Set on provider rows. */
  provider?: string
  label: string
  sent: number
  failed: number
}

export interface MessagingDeliveryTotals {
  /** Always all three channels, most sent first, then most failed. */
  channels: MessagingDeliveryRow[]
  /** Provider services that sent or failed anything, in the same order. */
  providers: MessagingDeliveryRow[]
}

export const MESSAGING_MESSAGES_DESCRIPTION =
  'Messages sent across all channels (push, email, SMS) during the selected period. Each delivery to an end-user target counts as one message.'

export const MESSAGING_FAILED_DESCRIPTION =
  'Deliveries that did not reach their target during the selected period, such as a provider error, an invalid address or an expired push token.'

export const MESSAGING_TOP_MESSAGES_DESCRIPTION =
  'Messages that reached the most targets during the selected period.'

export const MESSAGING_CHANNELS_DESCRIPTION =
  'Deliveries per channel during the selected period, with the share that reached their target.'

export const MESSAGING_PROVIDERS_DESCRIPTION =
  'Deliveries per provider service during the selected period. Providers of the same service are counted together.'

export const MESSAGING_TOPICS_DESCRIPTION =
  'Messaging topics in your project. Topics group subscribers for broadcast and targeted notifications.'

export const MESSAGING_TARGETS_DESCRIPTION =
  'Email addresses, phone numbers and push devices your users have registered as messaging targets.'

export const MESSAGING_SMS_DESCRIPTION =
  'SMS messages sent during the selected period. Each SMS segment delivered to a phone target counts as one message.'

export const MESSAGING_DOCS_HREF = '/docs/products/messaging'

/** Deliveries that reached their target read as success across Messaging. */
export const MESSAGING_DELIVERED_COLOR = 'var(--color-emerald-500)'

/** Deliveries that failed read as failures, in every theme. */
export const MESSAGING_FAILED_COLOR = 'var(--destructive)'

export function formatMessagingCountTotal(count: number): string {
  return formatCompactCount(count, { compact: true })
}

export function formatMessagingCountValue(count: number): string {
  return formatCompactCount(count, { compact: true })
}

/**
 * Share of attempted deliveries that reached their target, 0 to 100, or null
 * when nothing was attempted.
 */
export function getMessagingDeliveryRate(
  sent: number,
  failed: number,
): number | null {
  const attempted = sent + failed
  if (attempted <= 0) return null
  return (sent / attempted) * 100
}

/** `99.4%`, `100%`, `-` when nothing was attempted. */
export function formatMessagingDeliveryRate(rate: number | null): string {
  if (rate === null) return '-'
  if (rate >= 100) return '100%'
  // Never round a rate with failures up to 100%.
  const floored = Math.floor(rate * 10) / 10
  return `${floored.toLocaleString(undefined, { maximumFractionDigits: 1 })}%`
}

export { formatCompactCount as formatMessagingCountAxisValue } from '@/lib/usage/format-metric'

export { sumUsageChartPoints } from '@/lib/usage/usage-events-common'
export { getUsageChartLatestValue as getMessagingTopicsDisplayTotal } from '@/lib/usage/database-usage'
export { getUsageChartLatestValue as getMessagingTargetsDisplayTotal } from '@/lib/usage/database-usage'

async function fetchMessagingEventSeries(
  projectId: string,
  metric: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  // No dimensions: just the series and its change against the prior window.
  const overview = await fetchProjectUsageMetricsOverview(
    projectId,
    dateRange,
    [metric],
    interval,
    [],
    0,
    options,
  )

  return {
    changePercent: overview.changePercent,
    chartPoints: overview.chartPoints,
  }
}

async function fetchMessagingGaugeSeries(
  projectId: string,
  metrics: readonly string[],
  dateRange: DateRange | undefined,
  interval: UsageChartInterval,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  const overview = await fetchProjectUsageGaugesChartOverview(
    projectId,
    dateRange,
    metrics,
    interval,
    options?.queries,
    options?.logRetentionHours ?? DEFAULT_USAGE_LOG_RETENTION_HOURS,
  )

  return {
    changePercent: overview.changePercent,
    chartPoints: overview.chartPoints,
  }
}

export async function fetchProjectMessagingMessagesOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  return fetchMessagingEventSeries(
    projectId,
    MESSAGING_MESSAGES_SENT_EVENT_METRIC,
    dateRange,
    interval,
    options,
  )
}

export async function fetchProjectMessagingFailedOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  return fetchMessagingEventSeries(
    projectId,
    MESSAGING_MESSAGES_FAILED_EVENT_METRIC,
    dateRange,
    interval,
    options,
  )
}

export async function fetchProjectMessagingSmsOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  return fetchMessagingEventSeries(
    projectId,
    MESSAGING_SMS_SENT_EVENT_METRIC,
    dateRange,
    interval,
    options,
  )
}

/** Sent or failed series for one provider service, for its provider page. */
export async function fetchProjectMessagingProviderOverview(
  projectId: string,
  channel: MessagingChannel,
  provider: string,
  outcome: 'sent' | 'failed',
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  return fetchMessagingEventSeries(
    projectId,
    messagingProviderMetric(channel, provider, outcome),
    dateRange,
    interval,
    options,
  )
}

export async function fetchProjectMessagingTopicsOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  return fetchMessagingGaugeSeries(
    projectId,
    MESSAGING_TOPICS_GAUGE_METRICS,
    dateRange,
    interval,
    options,
  )
}

export async function fetchProjectMessagingTargetsOverview(
  projectId: string,
  dateRange: DateRange | undefined,
  interval: UsageChartInterval = DEFAULT_USAGE_CHART_INTERVAL,
  options?: FetchUsageOverviewOptions,
): Promise<MessagingUsageChartOverview> {
  return fetchMessagingGaugeSeries(
    projectId,
    MESSAGING_TARGETS_GAUGE_METRICS,
    dateRange,
    interval,
    options,
  )
}

/**
 * Delivered and failed totals per channel and per provider service over the
 * window. Channels come from their own counters rather than adding up the
 * provider services, so a service this list does not know yet still counts.
 */
export async function fetchProjectMessagingDeliveryTotals(
  projectId: string,
  dateRange: DateRange | undefined,
  queries?: string[],
  logRetentionHours: number = DEFAULT_USAGE_LOG_RETENTION_HOURS,
): Promise<MessagingDeliveryTotals> {
  const channelMetrics = MESSAGING_CHANNELS.flatMap((channel) => [
    messagingChannelMetric(channel, 'sent'),
    messagingChannelMetric(channel, 'failed'),
  ])
  const providerMetrics = MESSAGING_PROVIDER_SERVICES.flatMap((service) => [
    messagingProviderMetric(service.channel, service.provider, 'sent'),
    messagingProviderMetric(service.channel, service.provider, 'failed'),
  ])

  const totals = await fetchProjectUsageMetricTotals(
    projectId,
    [...channelMetrics, ...providerMetrics],
    dateRange,
    queries,
    logRetentionHours,
  )

  const channels = MESSAGING_CHANNELS.map((channel) => ({
    id: channel,
    channel,
    label: MESSAGING_CHANNEL_LABELS[channel],
    sent: totals.get(messagingChannelMetric(channel, 'sent')) ?? 0,
    failed: totals.get(messagingChannelMetric(channel, 'failed')) ?? 0,
  })).sort(byDeliveries)

  return {
    channels,
    providers: providerDeliveryRows(totals, MESSAGING_PROVIDER_SERVICES),
  }
}

/** Most sent first, then most failed; ties keep display order. */
function byDeliveries(a: MessagingDeliveryRow, b: MessagingDeliveryRow) {
  return b.sent - a.sent || b.failed - a.failed
}

/** Provider services that sent or failed anything, busiest first. */
function providerDeliveryRows(
  totals: Map<string, number>,
  services: readonly MessagingProviderService[],
): MessagingDeliveryRow[] {
  return services
    .map((service) => ({
      id: `${service.channel}.${service.provider}`,
      channel: service.channel,
      provider: service.provider,
      label: service.name,
      sent:
        totals.get(
          messagingProviderMetric(service.channel, service.provider, 'sent'),
        ) ?? 0,
      failed:
        totals.get(
          messagingProviderMetric(service.channel, service.provider, 'failed'),
        ) ?? 0,
    }))
    .filter((row) => row.sent + row.failed > 0)
    .sort(byDeliveries)
}

/** Deliveries in one bucket of a message's chart. */
export interface MessageDeliveryPoint {
  date: string
  day: Date
  sent: number
  failed: number
}

/** The stretch of time a message's deliveries chart covers. */
export interface MessageDeliveryWindow {
  from: Date
  to: Date
  interval: UsageChartInterval
}

/** Everything one message delivered and missed, and through which providers. */
export interface MessageDeliveryTotals {
  sent: number
  failed: number
  providers: MessagingDeliveryRow[]
}

const INTERVAL_MS: Record<UsageChartInterval, number> = {
  '1m': 60_000,
  '15m': 15 * 60_000,
  '1h': 60 * 60_000,
  '1d': 24 * 60 * 60_000,
}

/** Buckets in a message's deliveries chart. */
export const MESSAGE_DELIVERY_CHART_BUCKETS = 30

/** Buckets after the send finished, so its last batch is never on the edge. */
const MESSAGE_DELIVERY_TRAILING_BUCKETS = 4

/**
 * Where a message's deliveries chart looks: thirty buckets that end a few
 * after the worker finished, or after now while it is still sending. The
 * worker records each batch as it goes out, so the bars stack up just before
 * the end. Null for a message that has not sent anything (a draft, or one
 * still scheduled).
 */
export function getMessageDeliveryWindow(
  message: Pick<Models.Message, 'status' | 'deliveredAt'>,
  interval: UsageChartInterval,
  now: number,
): MessageDeliveryWindow | null {
  const end = message.deliveredAt
    ? Date.parse(message.deliveredAt)
    : message.status === 'processing'
      ? now
      : Number.NaN
  if (!Number.isFinite(end)) return null

  const step = INTERVAL_MS[interval]
  // Whole buckets, so a refetch asks for the same window.
  const lastBucket = Math.floor(end / step) * step
  const to = lastBucket + (MESSAGE_DELIVERY_TRAILING_BUCKETS + 1) * step - 1
  const from = to + 1 - MESSAGE_DELIVERY_CHART_BUCKETS * step

  return { from: new Date(from), to: new Date(to), interval }
}

/**
 * From the message's creation to an hour after it finished sending (or now),
 * so totals count every batch however long the send ran.
 */
export function getMessageDeliveryTotalsRange(
  message: Pick<Models.Message, '$createdAt' | 'deliveredAt'>,
  now: number,
): { from: Date; to: Date } {
  const created = Date.parse(message.$createdAt)
  const end = message.deliveredAt ? Date.parse(message.deliveredAt) : now
  return {
    from: new Date(created - 60_000),
    to: new Date(Math.min(end + 60 * 60_000, now)),
  }
}

function messageUsageQueries(messageId: string): string[] {
  return (
    buildUsageResourceFilterQueries({
      resourceType: MESSAGING_MESSAGE_RESOURCE_TYPE,
      resourceId: messageId,
    }) ?? []
  )
}

/** One message's delivered and failed recipients per bucket. */
export async function fetchProjectMessagingMessageDeliveries(
  projectId: string,
  messageId: string,
  window: MessageDeliveryWindow,
): Promise<MessageDeliveryPoint[]> {
  const series = await fetchProjectUsageMetricSeriesInWindow(
    projectId,
    [MESSAGING_MESSAGES_SENT_EVENT_METRIC, MESSAGING_MESSAGES_FAILED_EVENT_METRIC],
    window.from,
    window.to,
    window.interval,
    messageUsageQueries(messageId),
  )
  const sent = series.get(MESSAGING_MESSAGES_SENT_EVENT_METRIC) ?? []
  const failed = series.get(MESSAGING_MESSAGES_FAILED_EVENT_METRIC) ?? []

  return sent.map((point, index) => ({
    date: point.date,
    day: point.day,
    sent: point.total,
    failed: failed[index]?.total ?? 0,
  }))
}

/** One message's delivered and failed totals, split by provider service. */
export async function fetchProjectMessagingMessageTotals(
  projectId: string,
  messageId: string,
  channel: MessagingChannel,
  range: { from: Date; to: Date },
  logRetentionHours: number = DEFAULT_USAGE_LOG_RETENTION_HOURS,
): Promise<MessageDeliveryTotals> {
  const services = MESSAGING_PROVIDER_SERVICES.filter(
    (service) => service.channel === channel,
  )
  const totals = await fetchProjectUsageMetricTotals(
    projectId,
    [
      MESSAGING_MESSAGES_SENT_EVENT_METRIC,
      MESSAGING_MESSAGES_FAILED_EVENT_METRIC,
      ...services.flatMap((service) => [
        messagingProviderMetric(service.channel, service.provider, 'sent'),
        messagingProviderMetric(service.channel, service.provider, 'failed'),
      ]),
    ],
    range,
    messageUsageQueries(messageId),
    logRetentionHours,
  )

  return {
    sent: totals.get(MESSAGING_MESSAGES_SENT_EVENT_METRIC) ?? 0,
    failed: totals.get(MESSAGING_MESSAGES_FAILED_EVENT_METRIC) ?? 0,
    providers: providerDeliveryRows(totals, services),
  }
}

const PUSH_PROVIDER_SERVICES = MESSAGING_PROVIDER_SERVICES.filter(
  (service) => service.channel === 'push',
)

/**
 * Whether a message's push deliveries can be looked up: a push the worker has
 * sent (not a draft, scheduled or still sending) that finished inside the
 * plan's usage retention. A push scheduled long before it ran still counts.
 * Pass a null floor when retention is unlimited.
 */
export function hasPushDeliveries(
  message: Pick<Models.Message, 'providerType' | 'status' | 'deliveredAt'>,
  retentionFloor: Date | null,
): boolean {
  if (message.providerType !== 'push') return false
  if (message.status !== 'sent' && message.status !== 'failed') return false
  if (!message.deliveredAt) return false
  return (
    !retentionFloor ||
    Date.parse(message.deliveredAt) >= retentionFloor.getTime()
  )
}

type PushDeliveriesMessage = Pick<
  Models.Message,
  '$id' | '$createdAt' | 'scheduledAt' | 'deliveredAt'
>

/**
 * When a message started sending: its schedule if it ran on it, otherwise its
 * creation. A sent draft can keep a suggested time later than its real send,
 * so a schedule after `deliveredAt` doesn't count.
 */
function getSendStart(message: PushDeliveriesMessage): number {
  const scheduled = message.scheduledAt
    ? Date.parse(message.scheduledAt)
    : Number.NaN
  const delivered = message.deliveredAt
    ? Date.parse(message.deliveredAt)
    : Number.NaN
  return scheduled <= delivered ? scheduled : Date.parse(message.$createdAt)
}

/**
 * Where a page's push deliveries start: a minute before the earliest send
 * start, and never before the retention floor.
 */
export function getPushDeliveriesStart(
  messages: readonly PushDeliveriesMessage[],
  retentionFloor: Date | null,
): Date {
  const earliest = Math.min(
    ...messages.map((message) => getSendStart(message) - 60_000),
  )
  return new Date(Math.max(earliest, retentionFloor?.getTime() ?? earliest))
}

/**
 * Each message's push deliveries by provider service, busiest first, from
 * per-message totals. Every message asked for gets a list, empty when nothing
 * was recorded for it.
 */
export function getPushProviderRows(
  totalsByMessage: ReadonlyMap<string, Map<string, number>>,
  messageIds: readonly string[],
): Map<string, MessagingDeliveryRow[]> {
  return new Map(
    messageIds.map((messageId) => [
      messageId,
      providerDeliveryRows(
        totalsByMessage.get(messageId) ?? new Map(),
        PUSH_PROVIDER_SERVICES,
      ),
    ]),
  )
}

/**
 * Push deliveries by provider service for every message given, from one
 * request: from the oldest send to now, split by message.
 */
export async function fetchProjectMessagingPushProviderTotals(
  projectId: string,
  messages: readonly PushDeliveriesMessage[],
  logRetentionHours: number = DEFAULT_USAGE_LOG_RETENTION_HOURS,
): Promise<Map<string, MessagingDeliveryRow[]>> {
  if (messages.length === 0) return new Map()
  const now = Date.now()
  const from = getPushDeliveriesStart(
    messages,
    hasFiniteLogRetentionHours(logRetentionHours)
      ? getUsageLogRetentionFloor(logRetentionHours, now)
      : null,
  )
  const messageIds = messages.map((message) => message.$id)
  const totals = await fetchProjectUsageMetricTotalsByResource(
    projectId,
    PUSH_PROVIDER_SERVICES.flatMap((service) => [
      messagingProviderMetric('push', service.provider, 'sent'),
      messagingProviderMetric('push', service.provider, 'failed'),
    ]),
    MESSAGING_MESSAGE_RESOURCE_TYPE,
    messageIds,
    { from, to: new Date(now) },
    logRetentionHours,
  )
  return getPushProviderRows(totals, messageIds)
}

/** Messages that delivered to the most targets over the window. */
export async function fetchProjectMessagingTopMessages(
  projectId: string,
  dateRange: DateRange | undefined,
  queries?: string[],
  logRetentionHours: number = DEFAULT_USAGE_LOG_RETENTION_HOURS,
): Promise<UsageBreakdownItem[]> {
  return fetchProjectUsageEventBreakdown(
    projectId,
    MESSAGING_MESSAGES_SENT_EVENT_METRIC,
    dateRange,
    'resource',
    OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT,
    queries,
    undefined,
    MESSAGING_MESSAGE_RESOURCE_TYPE,
    logRetentionHours,
  )
}
