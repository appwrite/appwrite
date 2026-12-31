'use client'

import { useEffect, type ReactNode } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { DateRange } from 'react-day-picker'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import {
  AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
  AI_COST_BY_MODEL_DESCRIPTION,
  AI_COST_DESCRIPTION,
  AI_COST_EVENT_METRIC,
  AI_INPUT_TOKENS_DESCRIPTION,
  AI_INPUT_TOKENS_EVENT_METRIC,
  AI_OUTPUT_TOKENS_DESCRIPTION,
  AI_OUTPUT_TOKENS_EVENT_METRIC,
  AI_REQUESTS_BY_MODEL_DESCRIPTION,
  AI_REQUESTS_BY_STATUS_DESCRIPTION,
  AI_REQUESTS_DESCRIPTION,
  AI_REQUESTS_EVENT_METRIC,
  formatAICachedInputShare,
  formatAICount,
  getAICachedInputShare,
  getAICostPerRequest,
  getAIModelSpend,
  type AIUsageBreakdownDimension,
} from '@/lib/usage/ai-usage'
import { OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT } from '@/lib/usage/breakdown-limits'
import { formatUsd, type UsageChartAxisFormat } from '@/lib/usage/format-metric'
import { sumUsageChartPoints } from '@/lib/usage/usage-events-common'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import {
  refetchProjectAIUsageQueries,
  useProjectAIUsageBreakdown,
  useProjectAIUsageChart,
} from '@/lib/react-query/hooks'
import { useRefresh } from '@/components/global/shared/RefreshContext'
import { periodFilter } from '@/lib/ai/generation-links'
import { useT } from '@/lib/i18n/translate'
import { ViewGenerationsButton } from '../shared/ViewGenerations'
import { UsageTimeSeriesChartCard } from './_components/UsageTimeSeriesChartCard'
import { UsageBreakdownCard } from './_components/UsageMetricCard'

const AI_USAGE_ERROR = {
  title: "Couldn't load AI usage",
  message:
    "We couldn't fetch usage data from the server. Check your connection and try again.",
} as const

type AISectionProps = {
  projectId: string
  dateRange: DateRange | undefined
  chartInterval: UsageChartInterval
}

export function AISection({
  projectId,
  dateRange,
  chartInterval,
}: AISectionProps) {
  const queryClient = useQueryClient()
  const { registerRefreshHandler, unregisterRefreshHandler } = useRefresh()

  const costQuery = useProjectAIUsageChart(
    projectId,
    AI_COST_EVENT_METRIC,
    dateRange,
    true,
    chartInterval,
  )
  const costByModelQuery = useProjectAIUsageBreakdown(
    projectId,
    AI_COST_EVENT_METRIC,
    'resourceId',
    dateRange,
  )
  const requestsQuery = useProjectAIUsageChart(
    projectId,
    AI_REQUESTS_EVENT_METRIC,
    dateRange,
    true,
    chartInterval,
  )
  const requestsByStatusQuery = useProjectAIUsageBreakdown(
    projectId,
    AI_REQUESTS_EVENT_METRIC,
    'status',
    dateRange,
  )
  const requestsByModelQuery = useProjectAIUsageBreakdown(
    projectId,
    AI_REQUESTS_EVENT_METRIC,
    'resourceId',
    dateRange,
  )
  const inputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_INPUT_TOKENS_EVENT_METRIC,
    dateRange,
    true,
    chartInterval,
  )
  const cachedInputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_CACHED_INPUT_TOKENS_EVENT_METRIC,
    dateRange,
    true,
    chartInterval,
  )
  const outputTokensQuery = useProjectAIUsageChart(
    projectId,
    AI_OUTPUT_TOKENS_EVENT_METRIC,
    dateRange,
    true,
    chartInterval,
  )

  useEffect(() => {
    registerRefreshHandler(
      () => refetchProjectAIUsageQueries(queryClient, projectId),
      'Usage data',
    )
    return () => unregisterRefreshHandler()
  }, [queryClient, projectId, registerRefreshHandler, unregisterRefreshHandler])

  // Without requests there are no generations to show.
  const period = periodFilter(dateRange)
  const hasRequests =
    sumUsageChartPoints(requestsQuery.data?.chartPoints ?? []) > 0

  const handleRetryAll = () => {
    void refetchProjectAIUsageQueries(queryClient, projectId)
  }

  return (
    <div className="space-y-6">
      <AIChartCard
        title="Spend"
        description={AI_COST_DESCRIPTION}
        unitLabel=""
        chartGradientId="usage-ai-cost-gradient"
        query={costQuery}
        onRetry={handleRetryAll}
        formatValue={formatUsd}
        axisFormat="usd"
        headerAction={
          <CostPerRequest
            requestsQuery={requestsByModelQuery}
            costQuery={costByModelQuery}
          />
        }
      />

      <div className="grid items-stretch gap-6 lg:grid-cols-2">
        <AIBreakdownCard
          title="Spend by model"
          description={AI_COST_BY_MODEL_DESCRIPTION}
          dimension="resourceId"
          query={costByModelQuery}
          onRetry={handleRetryAll}
          formatValue={formatUsd}
        />
        <AIBreakdownCard
          title="Requests by model"
          description={AI_REQUESTS_BY_MODEL_DESCRIPTION}
          dimension="resourceId"
          query={requestsByModelQuery}
          onRetry={handleRetryAll}
        />
      </div>

      <div className="grid items-stretch gap-6 lg:grid-cols-2">
        <AIChartCard
          title="Requests"
          description={AI_REQUESTS_DESCRIPTION}
          unitLabel="requests"
          chartGradientId="usage-ai-requests-gradient"
          query={requestsQuery}
          onRetry={handleRetryAll}
          headerAction={
            hasRequests ? (
              <ViewGenerationsButton
                projectId={projectId}
                filters={period ? [period] : []}
              />
            ) : null
          }
        />
        <AIBreakdownCard
          title="Requests by status"
          description={AI_REQUESTS_BY_STATUS_DESCRIPTION}
          dimension="status"
          query={requestsByStatusQuery}
          onRetry={handleRetryAll}
        />
      </div>

      <div className="grid items-stretch gap-6 lg:grid-cols-2">
        <AIChartCard
          title="Input tokens"
          description={AI_INPUT_TOKENS_DESCRIPTION}
          unitLabel="tokens"
          chartGradientId="usage-ai-input-tokens-gradient"
          query={inputTokensQuery}
          onRetry={handleRetryAll}
          headerAction={
            <CachedInputTokens
              inputQuery={inputTokensQuery}
              cachedQuery={cachedInputTokensQuery}
            />
          }
        />
        <AIChartCard
          title="Output tokens"
          description={AI_OUTPUT_TOKENS_DESCRIPTION}
          unitLabel="tokens"
          chartGradientId="usage-ai-output-tokens-gradient"
          query={outputTokensQuery}
          onRetry={handleRetryAll}
        />
      </div>
    </div>
  )
}

type AIChartCardProps = {
  title: string
  description: string
  unitLabel: string
  chartGradientId: string
  query: ReturnType<typeof useProjectAIUsageChart>
  onRetry: () => void
  formatValue?: (value: number) => string
  axisFormat?: UsageChartAxisFormat
  headerAction?: ReactNode
}

/** One AI metric over time. */
function AIChartCard({
  title,
  description,
  unitLabel,
  chartGradientId,
  query,
  onRetry,
  formatValue = formatAICount,
  axisFormat,
  headerAction,
}: AIChartCardProps) {
  const chartPoints = query.isError ? [] : (query.data?.chartPoints ?? [])
  const chartLoading = getUsageChartLoadingProps(query, chartPoints)

  return (
    <UsageTimeSeriesChartCard
      title={title}
      description={description}
      unitLabel={unitLabel}
      chartGradientId={chartGradientId}
      total={sumUsageChartPoints(chartPoints)}
      changePercent={query.data?.changePercent ?? 0}
      chartPoints={chartPoints}
      isLoading={chartLoading.isLoading}
      isRefreshing={chartLoading.isRefreshing}
      isError={query.isError}
      queryError={query.error}
      errorTitle={AI_USAGE_ERROR.title}
      errorMessage={AI_USAGE_ERROR.message}
      formatTotal={formatValue}
      formatValue={formatValue}
      axisFormat={axisFormat}
      onRetry={onRetry}
      headerAction={headerAction}
    />
  )
}

/** What a request cost on average. Nothing until it is known. */
function CostPerRequest({
  requestsQuery,
  costQuery,
}: {
  requestsQuery: ReturnType<typeof useProjectAIUsageBreakdown>
  costQuery: ReturnType<typeof useProjectAIUsageBreakdown>
}) {
  const t = useT()
  if (requestsQuery.isError || costQuery.isError) return null
  const average = getAICostPerRequest(
    getAIModelSpend(requestsQuery.data ?? [], costQuery.data ?? []),
  )
  if (average === null) return null

  return (
    <div className="shrink-0 sm:text-end">
      <p className="text-[12px] text-muted-foreground">
        {t('Average per request')}
      </p>
      <p className="mt-1 text-[14px] font-medium tabular-nums text-foreground">
        {formatUsd(average)}
      </p>
    </div>
  )
}

/**
 * The input tokens read from the prompt cache, as a share of the input and a
 * count. Nothing until both have loaded, and nothing without input.
 */
function CachedInputTokens({
  inputQuery,
  cachedQuery,
}: {
  inputQuery: ReturnType<typeof useProjectAIUsageChart>
  cachedQuery: ReturnType<typeof useProjectAIUsageChart>
}) {
  const t = useT()
  if (!inputQuery.data || !cachedQuery.data) return null
  if (inputQuery.isError || cachedQuery.isError) return null
  const cached = sumUsageChartPoints(cachedQuery.data.chartPoints)
  const share = getAICachedInputShare(
    cached,
    sumUsageChartPoints(inputQuery.data.chartPoints),
  )
  if (share === null) return null

  return (
    <div className="shrink-0 sm:text-end">
      <p className="text-[12px] text-muted-foreground">{t('Cached')}</p>
      <p className="mt-1 text-[14px] font-medium tabular-nums text-foreground">
        {formatAICachedInputShare(share)}
      </p>
      <p className="text-[12px] tabular-nums text-muted-foreground">
        {t('{count} tokens').replace('{count}', formatAICount(cached))}
      </p>
    </div>
  )
}

type AIBreakdownCardProps = {
  title: string
  description: string
  dimension: AIUsageBreakdownDimension
  query: ReturnType<typeof useProjectAIUsageBreakdown>
  onRetry: () => void
  formatValue?: (value: number) => string
}

/** AI requests, or what they cost, split by one dimension: HTTP status, or model. */
function AIBreakdownCard({
  title,
  description,
  dimension,
  query,
  onRetry,
  formatValue = formatAICount,
}: AIBreakdownCardProps) {
  return (
    <UsageBreakdownCard
      title={title}
      description={description}
      dimension={dimension}
      items={
        query.isError
          ? []
          : (query.data ?? []).slice(0, OVERVIEW_ENDPOINT_BREAKDOWN_LIMIT)
      }
      labelVariant="default"
      countryLookups={null}
      isLoading={query.isLoading}
      isError={query.isError}
      error={query.error}
      errorTitle={AI_USAGE_ERROR.title}
      errorMessage={AI_USAGE_ERROR.message}
      formatValue={formatValue}
      onRetry={onRetry}
    />
  )
}
