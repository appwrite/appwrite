'use client'

import { useMemo } from 'react'
import {
  APPS_DOCS_HREF,
  formatAppsCount,
  getAppsDisplayTotal,
} from '@/lib/usage/apps-usage'
import { useProjectAppsChart } from '@/lib/react-query/hooks'
import { getUsageDateRangePresetByValue } from '@/lib/usage/usage-date-range-presets'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { UsageTimeSeriesChartCard } from '@/components/pages/projects/$projectId/usage/_components/UsageTimeSeriesChartCard'

type ProjectOAuth2AppInstallsChartProps = {
  projectId: string
  appId: string
}

/** One app's installs over the last 30 days, from the hourly usage gauges. */
export function ProjectOAuth2AppInstallsChart({
  projectId,
  appId,
}: ProjectOAuth2AppInstallsChartProps) {
  const dateRange = useMemo(
    () => getUsageDateRangePresetByValue('30d')?.getRange(),
    [],
  )
  const query = useProjectAppsChart(
    'installs',
    projectId,
    dateRange,
    true,
    '1d',
    appId,
  )
  const points = query.isError ? [] : (query.data?.chartPoints ?? [])
  const loading = getUsageChartLoadingProps(query, points)

  return (
    <UsageTimeSeriesChartCard
      title="Installs"
      description="Organizations that installed this app plus users who authorized it, over the last 30 days."
      unitLabel="installs"
      chartGradientId={`oauth2-app-installs-${appId}`}
      total={getAppsDisplayTotal(points)}
      changePercent={query.data?.changePercent ?? 0}
      chartPoints={points}
      isLoading={loading.isLoading}
      isRefreshing={loading.isRefreshing}
      isError={query.isError}
      queryError={query.error}
      errorTitle="Couldn't load installs"
      errorMessage="We couldn't fetch usage data from the server. Check your connection and try again."
      formatTotal={formatAppsCount}
      formatValue={formatAppsCount}
      onRetry={() => void query.refetch()}
      docsHref={APPS_DOCS_HREF}
    />
  )
}
