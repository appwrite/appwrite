import { useMemo } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import {
  providersQueryOptions,
  useOrganizationScopes,
  useProject,
  useProjectMessagingProviderChart,
} from '@/lib/react-query/hooks'
import {
  MESSAGING_PROVIDER_SERVICES,
  MESSAGING_DELIVERED_COLOR,
  MESSAGING_FAILED_COLOR,
  formatMessagingCountTotal,
  formatMessagingCountValue,
  isMessagingChannel,
  sumUsageChartPoints,
} from '@/lib/usage/messaging-usage'
import type { UsageChartPoint } from '@/lib/usage/usage-events-common'
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import { canSeeUsageNav } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import { DualUsageCard } from '../../shared/ResourceUsageCards'

const toTrend = (points: UsageChartPoint[]) =>
  points.map((point) => ({ label: point.date, value: point.total }))

const isInitial = (query: {
  isPending: boolean
  data?: unknown
  isError: boolean
}) => query.isPending && !query.data && !query.isError

/**
 * Sent and failed deliveries for a provider over the last day. Usage counts
 * by provider service, so when the project has more than one provider of
 * this service the card says the numbers are theirs together.
 */
export function ProviderDeliveriesCard({
  projectId,
  provider,
}: {
  projectId: string
  provider: Models.Provider
}) {
  const t = useT()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const showUsage = features.usageStats && canSeeUsageNav(access, features)
  const channel = isMessagingChannel(provider.type) ? provider.type : null

  const dateRange = useMemo(() => getStableUsageChartDateRange(), [])
  const sentQuery = useProjectMessagingProviderChart(
    projectId,
    channel,
    provider.provider,
    'sent',
    dateRange,
    showUsage,
  )
  const failedQuery = useProjectMessagingProviderChart(
    projectId,
    channel,
    provider.provider,
    'failed',
    dateRange,
    showUsage,
  )
  // Same first page the Providers tab opens on.
  const { data: providersData } = useQuery({
    ...providersQueryOptions(projectId),
    enabled: showUsage,
  })

  if (!showUsage || !channel) return null

  const sameService = (providersData?.providers ?? []).filter(
    (other) =>
      other.type === provider.type && other.provider === provider.provider,
  ).length
  const serviceName =
    MESSAGING_PROVIDER_SERVICES.find(
      (service) =>
        service.channel === channel && service.provider === provider.provider,
    )?.name ?? provider.provider

  const sentPoints = sentQuery.data?.chartPoints ?? []
  const failedPoints = failedQuery.data?.chartPoints ?? []
  const sent = sumUsageChartPoints(sentPoints)
  const failed = sumUsageChartPoints(failedPoints)

  return (
    <DualUsageCard
      title={t('Deliveries')}
      subtitle={
        sameService > 1
          ? t('Last 24 hours, all {service} providers').replace(
              '{service}',
              serviceName,
            )
          : t('Last 24 hours')
      }
      action={{
        href: {
          to: '/projects/$projectId/usage/$categoryId',
          params: { projectId, categoryId: 'messaging' },
        },
        label: t('View usage'),
      }}
      left={{
        title: t('Sent'),
        value: formatMessagingCountTotal(sent),
        change: sentQuery.data?.changePercent,
        loading: isInitial(sentQuery),
        hasActivity: sent > 0,
        trend: toTrend(sentPoints),
        color: MESSAGING_DELIVERED_COLOR,
        formatValue: formatMessagingCountValue,
        valueLabel: t('messages'),
        emptyTitle: t('No messages sent yet'),
        errorTitle: sentQuery.isError
          ? t("Couldn't load sent messages")
          : undefined,
      }}
      right={{
        title: t('Failed'),
        value: formatMessagingCountTotal(failed),
        change: failedQuery.data?.changePercent,
        loading: isInitial(failedQuery),
        hasActivity: failed > 0,
        trend: toTrend(failedPoints),
        color: MESSAGING_FAILED_COLOR,
        formatValue: formatMessagingCountValue,
        valueLabel: t('messages'),
        emptyTitle: t('No failed deliveries'),
        errorTitle: failedQuery.isError
          ? t("Couldn't load failed deliveries")
          : undefined,
      }}
    />
  )
}
