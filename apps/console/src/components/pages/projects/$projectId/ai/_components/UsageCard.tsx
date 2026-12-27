import { useMemo } from 'react'
import { useProjectAIUsageChart } from '@/lib/react-query/hooks'
import {
  AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
  AI_INPUT_TOKENS_EVENT_METRIC,
  AI_OUTPUT_TOKENS_EVENT_METRIC,
  AI_REQUESTS_EVENT_METRIC,
  formatAICachedInputShare,
  formatAICount,
  getAICachedInputShare,
} from '@/lib/usage/ai-usage'
import { getStableUsageChartDateRange } from '@/lib/usage/usage-date-range'
import {
  sumUsageChartPoints,
  type UsageChartPoint,
} from '@/lib/usage/usage-events-common'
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
 * AI requests, input tokens with the share read from the prompt cache, and
 * output tokens of the last 24 hours, with the link to the usage page.
 */
export function UsageCard({ projectId }: { projectId: string }) {
  const t = useT()
  const dateRange = useMemo(() => getStableUsageChartDateRange(), [])
  const requestsQuery = useProjectAIUsageChart(
    projectId,
    AI_REQUESTS_EVENT_METRIC,
    dateRange,
  )
  const inputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_INPUT_TOKENS_EVENT_METRIC,
    dateRange,
  )
  const cachedInputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
    dateRange,
  )
  const outputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_OUTPUT_TOKENS_EVENT_METRIC,
    dateRange,
  )

  const requestsPoints = requestsQuery.data?.chartPoints ?? []
  const inputTokensPoints = inputTokensQuery.data?.chartPoints ?? []
  const outputTokensPoints = outputTokensQuery.data?.chartPoints ?? []
  const requests = sumUsageChartPoints(requestsPoints)
  const inputTokens = sumUsageChartPoints(inputTokensPoints)
  const outputTokens = sumUsageChartPoints(outputTokensPoints)
  // A failed or loading cache query leaves the share out, never reads as 0%.
  const cachedShare =
    cachedInputTokensQuery.data && !cachedInputTokensQuery.isError
      ? getAICachedInputShare(
          sumUsageChartPoints(cachedInputTokensQuery.data.chartPoints),
          inputTokens,
        )
      : null

  return (
    <DualUsageCard
      title={t('Usage')}
      subtitle={t('Last 24 hours')}
      action={{
        href: {
          to: '/projects/$projectId/usage/$categoryId',
          params: { projectId, categoryId: 'ai' },
        },
        label: t('View usage'),
      }}
      left={{
        title: t('Requests'),
        value: formatAICount(requests),
        change: requestsQuery.data?.changePercent,
        loading: isInitial(requestsQuery),
        hasActivity: requests > 0,
        trend: toTrend(requestsPoints),
        color: 'var(--chart-brand)',
        formatValue: formatAICount,
        valueLabel: t('requests'),
        emptyTitle: t('No requests yet'),
        errorTitle: requestsQuery.isError
          ? t("Couldn't load requests")
          : undefined,
      }}
      middle={{
        title: t('Input tokens'),
        value: formatAICount(inputTokens),
        change: inputTokensQuery.data?.changePercent,
        loading: isInitial(inputTokensQuery),
        hasActivity: inputTokens > 0,
        trend: toTrend(inputTokensPoints),
        color: 'var(--chart-3)',
        formatValue: formatAICount,
        valueLabel: t('tokens'),
        emptyTitle: t('No input tokens yet'),
        errorTitle: inputTokensQuery.isError
          ? t("Couldn't load input tokens")
          : undefined,
        note:
          cachedShare === null
            ? undefined
            : t('{share} cached').replace(
                '{share}',
                formatAICachedInputShare(cachedShare),
              ),
      }}
      right={{
        title: t('Output tokens'),
        value: formatAICount(outputTokens),
        change: outputTokensQuery.data?.changePercent,
        loading: isInitial(outputTokensQuery),
        hasActivity: outputTokens > 0,
        trend: toTrend(outputTokensPoints),
        color: 'var(--chart-2)',
        formatValue: formatAICount,
        valueLabel: t('tokens'),
        emptyTitle: t('No output tokens yet'),
        errorTitle: outputTokensQuery.isError
          ? t("Couldn't load output tokens")
          : undefined,
      }}
    />
  )
}
