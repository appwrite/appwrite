import { useMemo, type ReactNode } from 'react'
import { Link } from '@tanstack/react-router'
import { useQuery } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import {
  messagesQueryOptions,
  providersQueryOptions,
  topicsQueryOptions,
  useOrganizationScopes,
  useProject,
  useProjectMessagingDeliveryTotals,
  useProjectMessagingFailedChart,
  useProjectMessagingMessagesChart,
  useProjectMessagingTargetsChart,
} from '@/lib/react-query/hooks'
import {
  MESSAGING_DELIVERED_COLOR,
  MESSAGING_FAILED_COLOR,
  formatMessagingCountTotal,
  formatMessagingCountValue,
  formatMessagingDeliveryRate,
  getMessagingDeliveryRate,
  getMessagingTargetsDisplayTotal,
  sumUsageChartPoints,
} from '@/lib/usage/messaging-usage'
import type { UsageChartPoint } from '@/lib/usage/usage-events-common'
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import { canSeeUsageNav, canWriteMessages } from '@/lib/console-access-checks'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useT } from '@/lib/i18n/translate'
import {
  OverviewStatTiles,
  type OverviewStatTile,
} from '../shared/OverviewStatTiles'
import { DualUsageCard } from '../shared/ResourceUsageCards'
import { DeliveryBreakdown } from './_components/DeliveryBreakdown'
import { RecentMessagesCard } from './_components/RecentMessagesCard'

/** List totals stop counting here (APP_LIMIT_COUNT on the server). */
const LIST_TOTAL_LIMIT = 5000

function formatListTotal(total: number) {
  return total >= LIST_TOTAL_LIMIT
    ? `${LIST_TOTAL_LIMIT.toLocaleString()}+`
    : total.toLocaleString()
}

const toTrend = (points: UsageChartPoint[]) =>
  points.map((point) => ({ label: point.date, value: point.total }))

const isInitial = (query: {
  isPending: boolean
  data?: unknown
  isError: boolean
}) => query.isPending && !query.data && !query.isError

/** Card chrome shared with the Activity card: title row, body, link footer. */
function OverviewCard({
  title,
  subtitle,
  action,
  children,
}: {
  title: string
  subtitle: string
  action: { to: string; params: Record<string, string>; label: string }
  children: ReactNode
}) {
  return (
    <div className="flex flex-col overflow-hidden rounded-xl border border-border bg-card/50">
      <div className="flex h-16 items-center justify-between gap-3 px-6">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold leading-5 text-foreground">
            {title}
          </h3>
          <p className="h-4 truncate text-[12px] leading-4 text-muted-foreground">
            {subtitle}
          </p>
        </div>
      </div>
      <div className="flex flex-1 flex-col border-t border-border">
        {children}
      </div>
      <div className="flex h-[68px] items-center justify-end border-t border-border bg-muted/30 px-6">
        <Button size="sm" variant="outline" className="h-9 text-[13px]" asChild>
          <Link to={action.to} params={action.params}>
            {action.label}
          </Link>
        </Button>
      </div>
    </div>
  )
}

export function Overview({ projectId }: { projectId: string }) {
  const t = useT()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const showUsage = features.usageStats && canSeeUsageNav(access, features)
  const createDisabled = !canWriteMessages(access, features)

  // Same first pages the Messages, Topics and Providers tabs open on.
  const { data: messagesData, isLoading: messagesLoading } = useQuery({
    ...messagesQueryOptions(projectId),
    // Keep a sending message's status current, as the Messages tab does.
    refetchInterval: (query) =>
      query.state.data?.messages.some(
        (message) => message.status === 'processing',
      )
        ? 2000
        : false,
  })
  const { data: topicsData, isLoading: topicsLoading } = useQuery(
    topicsQueryOptions(projectId),
  )
  const { data: providersData, isLoading: providersLoading } = useQuery(
    providersQueryOptions(projectId),
  )
  const messages = messagesData?.messages ?? []
  const providers = providersData?.providers ?? []
  const enabledProviders = providers.filter((provider) => provider.enabled)

  const dateRange = useMemo(() => getStableUsageChartDateRange(), [])
  const sentQuery = useProjectMessagingMessagesChart(
    projectId,
    dateRange,
    showUsage,
  )
  const failedQuery = useProjectMessagingFailedChart(
    projectId,
    dateRange,
    showUsage,
  )
  const targetsQuery = useProjectMessagingTargetsChart(
    projectId,
    dateRange,
    showUsage,
  )
  const deliveryQuery = useProjectMessagingDeliveryTotals(
    projectId,
    dateRange,
    showUsage,
  )

  const sentPoints = sentQuery.data?.chartPoints ?? []
  const failedPoints = failedQuery.data?.chartPoints ?? []
  const sent = sumUsageChartPoints(sentPoints)
  const failed = sumUsageChartPoints(failedPoints)
  const deliveryRate = getMessagingDeliveryRate(sent, failed)
  const targets = getMessagingTargetsDisplayTotal(
    targetsQuery.data?.chartPoints ?? [],
  )
  const deliveryError = deliveryQuery.isError
    ? t("Couldn't load deliveries")
    : undefined

  const usageTiles: OverviewStatTile[] = showUsage
    ? [
        {
          label: t('Sent'),
          hint: t('24h'),
          value: sentQuery.isError ? '-' : formatMessagingCountTotal(sent),
          change: sentQuery.isError ? undefined : sentQuery.data?.changePercent,
          loading: isInitial(sentQuery),
        },
        {
          label: t('Failed'),
          hint: t('24h'),
          value: failedQuery.isError ? '-' : formatMessagingCountTotal(failed),
          change: failedQuery.isError
            ? undefined
            : failedQuery.data?.changePercent,
          invert: true,
          loading: isInitial(failedQuery),
        },
        {
          label: t('Delivery rate'),
          hint: t('24h'),
          value:
            sentQuery.isError || failedQuery.isError
              ? '-'
              : formatMessagingDeliveryRate(deliveryRate),
          loading: isInitial(sentQuery) || isInitial(failedQuery),
        },
      ]
    : [
        {
          label: t('Messages'),
          value: formatListTotal(messagesData?.total ?? 0),
          loading: messagesLoading,
        },
      ]

  return (
    <div className="space-y-6">
      <OverviewStatTiles
        items={[
          ...usageTiles,
          {
            label: t('Topics'),
            value: formatListTotal(topicsData?.total ?? 0),
            loading: topicsLoading,
          },
          ...(showUsage
            ? [
                {
                  label: t('Targets'),
                  value: targetsQuery.isError
                    ? '-'
                    : formatMessagingCountTotal(targets),
                  loading: isInitial(targetsQuery),
                },
              ]
            : []),
          {
            label: t('Providers'),
            value: t('{enabled} of {total}')
              .replace('{enabled}', enabledProviders.length.toLocaleString())
              .replace('{total}', (providersData?.total ?? 0).toLocaleString()),
            hint:
              providersData && enabledProviders.length > 0
                ? t('enabled')
                : undefined,
            loading: providersLoading,
          },
        ]}
      />

      <RecentMessagesCard
        projectId={projectId}
        messages={messages}
        totalLabel={formatListTotal(messagesData?.total ?? 0)}
        createDisabled={createDisabled}
        createDisabledTooltip={
          createDisabled
            ? t("You don't have permission to create messages.") // pragma: allowlist secret
            : undefined
        }
      />

      {showUsage ? (
        <>
          <DualUsageCard
            title={t('Deliveries')}
            subtitle={t('Last 24 hours')}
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

          <div className="grid items-stretch gap-6 lg:grid-cols-2">
            <OverviewCard
              title={t('Channels')}
              subtitle={t('Last 24 hours')}
              action={{
                to: '/projects/$projectId/usage/$categoryId',
                params: { projectId, categoryId: 'messaging' },
                label: t('View usage'),
              }}
            >
              <DeliveryBreakdown
                kind="channel"
                rows={deliveryQuery.data?.channels ?? []}
                loading={isInitial(deliveryQuery)}
                errorTitle={deliveryError}
                emptyTitle={t('No messages sent yet')}
              />
            </OverviewCard>
            <OverviewCard
              title={t('Providers')}
              subtitle={t('Last 24 hours')}
              action={{
                to: '/projects/$projectId/messaging/providers',
                params: { projectId },
                label: t('View providers'),
              }}
            >
              <DeliveryBreakdown
                kind="provider"
                rows={deliveryQuery.data?.providers ?? []}
                loading={isInitial(deliveryQuery)}
                errorTitle={deliveryError}
                emptyTitle={t('No provider sent anything in the last 24 hours')}
              />
            </OverviewCard>
          </div>
        </>
      ) : null}
    </div>
  )
}
