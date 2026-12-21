'use client'

import { useEffect, useMemo, type ReactNode } from 'react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import type { DateRange } from 'react-day-picker'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import {
  MESSAGING_CHANNELS_DESCRIPTION,
  MESSAGING_DOCS_HREF,
  MESSAGING_FAILED_DESCRIPTION,
  MESSAGING_MESSAGES_DESCRIPTION,
  MESSAGING_PROVIDERS_DESCRIPTION,
  MESSAGING_SMS_DESCRIPTION,
  MESSAGING_TARGETS_DESCRIPTION,
  MESSAGING_TOP_MESSAGES_DESCRIPTION,
  MESSAGING_TOPICS_DESCRIPTION,
  formatMessagingCountTotal,
  formatMessagingCountValue,
  getMessagingTargetsDisplayTotal,
  getMessagingTopicsDisplayTotal,
  sumUsageChartPoints,
} from '@/lib/usage/messaging-usage'
import type { UsageBreakdownItem } from '@/lib/usage/requests-breakdowns'
import {
  messagesByIdQueryOptions,
  refetchProjectMessagingUsageQueries,
  useProjectMessagingDeliveryTotals,
  useProjectMessagingFailedChart,
  useProjectMessagingMessagesChart,
  useProjectMessagingSmsChart,
  useProjectMessagingTargetsChart,
  useProjectMessagingTopMessages,
  useProjectMessagingTopicsChart,
} from '@/lib/react-query/hooks'
import {
  formatPushDataKeys,
  getMessagePreview,
  getPushDataContent,
  isDataOnlyPush,
} from '@/lib/messaging/message-preview'
import { useT } from '@/lib/i18n/translate'
import { useRefresh } from '@/components/global/shared/RefreshContext'
import { UsageTimeSeriesChartCard } from './_components/UsageTimeSeriesChartCard'
import { UsageResourceBreakdownCard } from './_components/UsageResourceBreakdownCard'
import {
  UsageBreakdownListError,
  UsageMetricCardFooter,
  UsageMetricCardShell,
} from './_components/UsageMetricCard'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { DeliveryBreakdown } from '../messaging/_components/DeliveryBreakdown'

const MESSAGING_USAGE_ERROR = {
  title: "Couldn't load messaging usage",
  message:
    "We couldn't fetch usage data from the server. Check your connection and try again.",
} as const

type MessagingSectionProps = {
  projectId: string
  dateRange: DateRange | undefined
  chartInterval: UsageChartInterval
}

/** Channel or provider deliveries, in the usage page's card chrome. */
function DeliveryBreakdownCard({
  title,
  description,
  children,
}: {
  title: string
  description: string
  children: ReactNode
}) {
  const t = useT()
  return (
    <UsageMetricCardShell>
      <div className="flex shrink-0 items-center border-b border-border px-4 py-4">
        <h3 className="text-[14px] font-medium text-foreground">{t(title)}</h3>
      </div>
      <div className="flex min-h-[236px] flex-1 flex-col">{children}</div>
      <UsageMetricCardFooter
        description={description}
        docsHref={MESSAGING_DOCS_HREF}
      />
    </UsageMetricCardShell>
  )
}

export function MessagingSection({
  projectId,
  dateRange,
  chartInterval,
}: MessagingSectionProps) {
  const t = useT()
  const queryClient = useQueryClient()
  const { registerRefreshHandler, unregisterRefreshHandler } = useRefresh()

  const messagesQuery = useProjectMessagingMessagesChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const failedQuery = useProjectMessagingFailedChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const topMessagesQuery = useProjectMessagingTopMessages(projectId, dateRange)
  const deliveryQuery = useProjectMessagingDeliveryTotals(projectId, dateRange)
  const smsQuery = useProjectMessagingSmsChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const topicsQuery = useProjectMessagingTopicsChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const targetsQuery = useProjectMessagingTargetsChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )

  // Top message rows carry message IDs; name them after their subject or title.
  const messageIds = useMemo(
    () =>
      (topMessagesQuery.data ?? [])
        .map((item) => item.resourceId)
        .filter((id): id is string => !!id),
    [topMessagesQuery.data],
  )
  const messageNamesQuery = useQuery(
    messagesByIdQueryOptions(projectId, messageIds),
  )
  const topMessageItems = useMemo<UsageBreakdownItem[]>(() => {
    const names = new Map(
      (messageNamesQuery.data ?? []).map((message) => [
        message.$id,
        getMessagePreview(message) ??
          (isDataOnlyPush(message)
            ? getPushDataContent(message).title || formatPushDataKeys(message)
            : t('No content')),
      ]),
    )
    return (topMessagesQuery.isError ? [] : (topMessagesQuery.data ?? [])).map(
      (item) => {
        const name = item.resourceId ? names.get(item.resourceId) : null
        return name ? { ...item, label: name } : item
      },
    )
  }, [
    topMessagesQuery.isError,
    topMessagesQuery.data,
    messageNamesQuery.data,
    t,
  ])

  useEffect(() => {
    registerRefreshHandler(
      () => refetchProjectMessagingUsageQueries(queryClient, projectId),
      'Usage data',
    )
    return () => unregisterRefreshHandler()
  }, [queryClient, projectId, registerRefreshHandler, unregisterRefreshHandler])

  const handleRetryAll = () => {
    void refetchProjectMessagingUsageQueries(queryClient, projectId)
  }

  const messagesPoints = messagesQuery.isError
    ? []
    : (messagesQuery.data?.chartPoints ?? [])
  const failedPoints = failedQuery.isError
    ? []
    : (failedQuery.data?.chartPoints ?? [])
  const smsPoints = smsQuery.isError ? [] : (smsQuery.data?.chartPoints ?? [])
  const topicsPoints = topicsQuery.isError
    ? []
    : (topicsQuery.data?.chartPoints ?? [])
  const targetsPoints = targetsQuery.isError
    ? []
    : (targetsQuery.data?.chartPoints ?? [])

  const messagesLoading = getUsageChartLoadingProps(
    messagesQuery,
    messagesPoints,
  )
  const failedLoading = getUsageChartLoadingProps(failedQuery, failedPoints)
  const smsLoading = getUsageChartLoadingProps(smsQuery, smsPoints)
  const topicsLoading = getUsageChartLoadingProps(topicsQuery, topicsPoints)
  const targetsLoading = getUsageChartLoadingProps(targetsQuery, targetsPoints)
  const deliveryLoading = deliveryQuery.isLoading && !deliveryQuery.data

  return (
    <div className="space-y-6">
      <UsageTimeSeriesChartCard
        title="Messages sent"
        description={MESSAGING_MESSAGES_DESCRIPTION}
        unitLabel="messages"
        chartGradientId="usage-messaging-messages-gradient"
        monitorMetric="messages.sent"
        total={sumUsageChartPoints(messagesPoints)}
        changePercent={messagesQuery.data?.changePercent ?? 0}
        chartPoints={messagesPoints}
        isLoading={messagesLoading.isLoading}
        isRefreshing={messagesLoading.isRefreshing}
        isError={messagesQuery.isError}
        queryError={messagesQuery.error}
        errorTitle={MESSAGING_USAGE_ERROR.title}
        errorMessage={MESSAGING_USAGE_ERROR.message}
        formatTotal={formatMessagingCountTotal}
        formatValue={formatMessagingCountValue}
        onRetry={handleRetryAll}
        docsHref={MESSAGING_DOCS_HREF}
      />

      <div className="grid items-stretch gap-6 lg:grid-cols-2">
        <UsageTimeSeriesChartCard
          title="Failed messages"
          description={MESSAGING_FAILED_DESCRIPTION}
          unitLabel="messages"
          chartGradientId="usage-messaging-failed-gradient"
          monitorMetric="messages.failed"
          total={sumUsageChartPoints(failedPoints)}
          changePercent={failedQuery.data?.changePercent ?? 0}
          chartPoints={failedPoints}
          isLoading={failedLoading.isLoading}
          isRefreshing={failedLoading.isRefreshing}
          isError={failedQuery.isError}
          queryError={failedQuery.error}
          errorTitle={MESSAGING_USAGE_ERROR.title}
          errorMessage={MESSAGING_USAGE_ERROR.message}
          formatTotal={formatMessagingCountTotal}
          formatValue={formatMessagingCountValue}
          onRetry={handleRetryAll}
          docsHref={MESSAGING_DOCS_HREF}
        />

        <UsageResourceBreakdownCard
          title="Top messages"
          description={MESSAGING_TOP_MESSAGES_DESCRIPTION}
          items={topMessageItems}
          isLoading={topMessagesQuery.isLoading}
          isError={topMessagesQuery.isError}
          error={topMessagesQuery.error}
          resourceNamesResolved={
            messageIds.length === 0 || !messageNamesQuery.isPending
          }
          errorTitle={MESSAGING_USAGE_ERROR.title}
          errorMessage={MESSAGING_USAGE_ERROR.message}
          formatValue={formatMessagingCountValue}
          onRetry={handleRetryAll}
        />
      </div>

      <div className="grid items-stretch gap-6 lg:grid-cols-2">
        <DeliveryBreakdownCard
          title="Channels"
          description={MESSAGING_CHANNELS_DESCRIPTION}
        >
          {deliveryQuery.isError ? (
            <div className="p-4">
              <UsageBreakdownListError
                title={MESSAGING_USAGE_ERROR.title}
                message={MESSAGING_USAGE_ERROR.message}
                error={deliveryQuery.error}
                onRetry={handleRetryAll}
              />
            </div>
          ) : (
            <DeliveryBreakdown
              kind="channel"
              rows={deliveryQuery.data?.channels ?? []}
              loading={deliveryLoading}
              inset="px-4"
              emptyTitle={t('No data for this date range')}
            />
          )}
        </DeliveryBreakdownCard>

        <DeliveryBreakdownCard
          title="Providers"
          description={MESSAGING_PROVIDERS_DESCRIPTION}
        >
          {deliveryQuery.isError ? (
            <div className="p-4">
              <UsageBreakdownListError
                title={MESSAGING_USAGE_ERROR.title}
                message={MESSAGING_USAGE_ERROR.message}
                error={deliveryQuery.error}
                onRetry={handleRetryAll}
              />
            </div>
          ) : (
            <DeliveryBreakdown
              kind="provider"
              rows={deliveryQuery.data?.providers ?? []}
              loading={deliveryLoading}
              inset="px-4"
              emptyTitle={t('No data for this date range')}
            />
          )}
        </DeliveryBreakdownCard>
      </div>

      <div className="grid items-stretch gap-6 lg:grid-cols-2 xl:grid-cols-3">
        <UsageTimeSeriesChartCard
          title="SMS messages"
          description={MESSAGING_SMS_DESCRIPTION}
          unitLabel="messages"
          chartGradientId="usage-messaging-sms-gradient"
          monitorMetric="messages.sms.sent"
          total={sumUsageChartPoints(smsPoints)}
          changePercent={smsQuery.data?.changePercent ?? 0}
          chartPoints={smsPoints}
          isLoading={smsLoading.isLoading}
          isRefreshing={smsLoading.isRefreshing}
          isError={smsQuery.isError}
          queryError={smsQuery.error}
          errorTitle={MESSAGING_USAGE_ERROR.title}
          errorMessage={MESSAGING_USAGE_ERROR.message}
          formatTotal={formatMessagingCountTotal}
          formatValue={formatMessagingCountValue}
          onRetry={handleRetryAll}
          docsHref={MESSAGING_DOCS_HREF}
        />

        <UsageTimeSeriesChartCard
          title="Topics"
          monitorMetric="topics"
          description={MESSAGING_TOPICS_DESCRIPTION}
          unitLabel="topics"
          chartGradientId="usage-messaging-topics-gradient"
          total={getMessagingTopicsDisplayTotal(topicsPoints)}
          changePercent={topicsQuery.data?.changePercent ?? 0}
          chartPoints={topicsPoints}
          isLoading={topicsLoading.isLoading}
          isRefreshing={topicsLoading.isRefreshing}
          isError={topicsQuery.isError}
          queryError={topicsQuery.error}
          errorTitle={MESSAGING_USAGE_ERROR.title}
          errorMessage={MESSAGING_USAGE_ERROR.message}
          formatTotal={formatMessagingCountTotal}
          formatValue={formatMessagingCountValue}
          onRetry={handleRetryAll}
          docsHref={MESSAGING_DOCS_HREF}
        />

        <UsageTimeSeriesChartCard
          title="Targets"
          description={MESSAGING_TARGETS_DESCRIPTION}
          unitLabel="targets"
          chartGradientId="usage-messaging-targets-gradient"
          total={getMessagingTargetsDisplayTotal(targetsPoints)}
          changePercent={targetsQuery.data?.changePercent ?? 0}
          chartPoints={targetsPoints}
          isLoading={targetsLoading.isLoading}
          isRefreshing={targetsLoading.isRefreshing}
          isError={targetsQuery.isError}
          queryError={targetsQuery.error}
          errorTitle={MESSAGING_USAGE_ERROR.title}
          errorMessage={MESSAGING_USAGE_ERROR.message}
          formatTotal={formatMessagingCountTotal}
          formatValue={formatMessagingCountValue}
          onRetry={handleRetryAll}
          docsHref={MESSAGING_DOCS_HREF}
        />
      </div>
    </div>
  )
}
