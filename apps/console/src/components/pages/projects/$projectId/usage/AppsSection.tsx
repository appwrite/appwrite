'use client'

import { useEffect } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { DateRange } from 'react-day-picker'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import {
  APPS_COUNT_DESCRIPTION,
  APPS_DOCS_HREF,
  APPS_INSTALLS_DESCRIPTION,
  formatAppsCount,
  getAppsDisplayTotal,
} from '@/lib/usage/apps-usage'
import {
  refetchProjectAppsUsageQueries,
  useProjectAppsChart,
} from '@/lib/react-query/hooks'
import { useRefresh } from '@/components/global/shared/RefreshContext'
import { UsageTimeSeriesChartCard } from './_components/UsageTimeSeriesChartCard'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'

const APPS_USAGE_ERROR = {
  title: "Couldn't load apps usage",
  message:
    "We couldn't fetch usage data from the server. Check your connection and try again.",
} as const

type AppsSectionProps = {
  projectId: string
  dateRange: DateRange | undefined
  chartInterval: UsageChartInterval
}

export function AppsSection({
  projectId,
  dateRange,
  chartInterval,
}: AppsSectionProps) {
  const queryClient = useQueryClient()
  const { registerRefreshHandler, unregisterRefreshHandler } = useRefresh()

  const installsQuery = useProjectAppsChart(
    'installs',
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const countQuery = useProjectAppsChart(
    'count',
    projectId,
    dateRange,
    true,
    chartInterval,
  )

  useEffect(() => {
    registerRefreshHandler(
      () => refetchProjectAppsUsageQueries(queryClient, projectId),
      'Usage data',
    )
    return () => unregisterRefreshHandler()
  }, [queryClient, projectId, registerRefreshHandler, unregisterRefreshHandler])

  const handleRetryAll = () => {
    void refetchProjectAppsUsageQueries(queryClient, projectId)
  }

  const installsPoints = installsQuery.isError
    ? []
    : (installsQuery.data?.chartPoints ?? [])
  const countPoints = countQuery.isError
    ? []
    : (countQuery.data?.chartPoints ?? [])

  const installsLoading = getUsageChartLoadingProps(
    installsQuery,
    installsPoints,
  )
  const countLoading = getUsageChartLoadingProps(countQuery, countPoints)

  return (
    <div className="space-y-6">
      <UsageTimeSeriesChartCard
        title="Installs"
        description={APPS_INSTALLS_DESCRIPTION}
        unitLabel="installs"
        chartGradientId="usage-apps-installs-gradient"
        total={getAppsDisplayTotal(installsPoints)}
        changePercent={installsQuery.data?.changePercent ?? 0}
        chartPoints={installsPoints}
        isLoading={installsLoading.isLoading}
        isRefreshing={installsLoading.isRefreshing}
        isError={installsQuery.isError}
        queryError={installsQuery.error}
        errorTitle={APPS_USAGE_ERROR.title}
        errorMessage={APPS_USAGE_ERROR.message}
        formatTotal={formatAppsCount}
        formatValue={formatAppsCount}
        onRetry={handleRetryAll}
        docsHref={APPS_DOCS_HREF}
      />

      <UsageTimeSeriesChartCard
        title="Apps"
        description={APPS_COUNT_DESCRIPTION}
        unitLabel="apps"
        chartGradientId="usage-apps-count-gradient"
        total={getAppsDisplayTotal(countPoints)}
        changePercent={countQuery.data?.changePercent ?? 0}
        chartPoints={countPoints}
        isLoading={countLoading.isLoading}
        isRefreshing={countLoading.isRefreshing}
        isError={countQuery.isError}
        queryError={countQuery.error}
        errorTitle={APPS_USAGE_ERROR.title}
        errorMessage={APPS_USAGE_ERROR.message}
        formatTotal={formatAppsCount}
        formatValue={formatAppsCount}
        onRetry={handleRetryAll}
        docsHref={APPS_DOCS_HREF}
      />
    </div>
  )
}
