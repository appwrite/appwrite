'use client'

import { useEffect } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { DateRange } from 'react-day-picker'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import {
  AUTH_DAU_DESCRIPTION,
  AUTH_DAU_GAUGE_METRIC,
  AUTH_DOCS_HREF,
  AUTH_MAU_DESCRIPTION,
  AUTH_OTP_DESCRIPTION,
  AUTH_SIGNUPS_DESCRIPTION,
  AUTH_WAU_DESCRIPTION,
  AUTH_WAU_GAUGE_METRIC,
  formatAuthMauTotal,
  formatAuthMauValue,
  formatAuthOtpTotal,
  formatAuthOtpValue,
  formatAuthSignupsTotal,
  formatAuthSignupsValue,
  getAuthMauDisplayTotal,
  getAuthSignupsDisplayTotal,
  sumUsageChartPoints,
} from '@/lib/usage/auth-usage'
import {
  refetchProjectAuthUsageQueries,
  useProjectAuthMauChart,
  useProjectAuthOtpChart,
  useProjectAuthSignupsChart,
} from '@/lib/react-query/hooks'
import { useRefresh } from '@/components/global/shared/RefreshContext'
import { UsageTimeSeriesChartCard } from './_components/UsageTimeSeriesChartCard'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'

const AUTH_USAGE_ERROR = {
  title: "Couldn't load auth usage",
  message:
    "We couldn't fetch usage data from the server. Check your connection and try again.",
} as const

type AuthSectionProps = {
  projectId: string
  dateRange: DateRange | undefined
  chartInterval: UsageChartInterval
}

export function AuthSection({
  projectId,
  dateRange,
  chartInterval,
}: AuthSectionProps) {
  const queryClient = useQueryClient()
  const { registerRefreshHandler, unregisterRefreshHandler } = useRefresh()

  const mauQuery = useProjectAuthMauChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const wauQuery = useProjectAuthMauChart(
    projectId,
    dateRange,
    true,
    chartInterval,
    AUTH_WAU_GAUGE_METRIC,
  )
  const dauQuery = useProjectAuthMauChart(
    projectId,
    dateRange,
    true,
    chartInterval,
    AUTH_DAU_GAUGE_METRIC,
  )
  const otpQuery = useProjectAuthOtpChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const signupsQuery = useProjectAuthSignupsChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )

  useEffect(() => {
    registerRefreshHandler(
      () => refetchProjectAuthUsageQueries(queryClient, projectId),
      'Usage data',
    )
    return () => unregisterRefreshHandler()
  }, [
    queryClient,
    projectId,
    registerRefreshHandler,
    unregisterRefreshHandler,
  ])

  const handleRetryAll = () => {
    void refetchProjectAuthUsageQueries(queryClient, projectId)
  }

  const mauPoints = mauQuery.isError ? [] : (mauQuery.data?.chartPoints ?? [])
  const wauPoints = wauQuery.isError ? [] : (wauQuery.data?.chartPoints ?? [])
  const dauPoints = dauQuery.isError ? [] : (dauQuery.data?.chartPoints ?? [])
  const otpPoints = otpQuery.isError ? [] : (otpQuery.data?.chartPoints ?? [])
  const signupsPoints = signupsQuery.isError
    ? []
    : (signupsQuery.data?.chartPoints ?? [])

  const mauLoading = getUsageChartLoadingProps(mauQuery, mauPoints)
  const wauLoading = getUsageChartLoadingProps(wauQuery, wauPoints)
  const dauLoading = getUsageChartLoadingProps(dauQuery, dauPoints)
  const otpLoading = getUsageChartLoadingProps(otpQuery, otpPoints)
  const signupsLoading = getUsageChartLoadingProps(signupsQuery, signupsPoints)

  return (
    <div className="space-y-6">
      <UsageTimeSeriesChartCard
        title="Monthly active users"
        description={AUTH_MAU_DESCRIPTION}
        unitLabel="users"
        chartGradientId="usage-auth-mau-gradient"
        monitorMetric="users.mau"
        total={getAuthMauDisplayTotal(mauPoints)}
        changePercent={mauQuery.data?.changePercent ?? 0}
        chartPoints={mauPoints}
        isLoading={mauLoading.isLoading}
        isRefreshing={mauLoading.isRefreshing}
        isError={mauQuery.isError}
        queryError={mauQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthMauTotal}
        formatValue={formatAuthMauValue}
        onRetry={handleRetryAll}
        docsHref={AUTH_DOCS_HREF}
      />

      <UsageTimeSeriesChartCard
        title="Weekly active users"
        description={AUTH_WAU_DESCRIPTION}
        unitLabel="users"
        chartGradientId="usage-auth-wau-gradient"
        total={getAuthMauDisplayTotal(wauPoints)}
        changePercent={wauQuery.data?.changePercent ?? 0}
        chartPoints={wauPoints}
        isLoading={wauLoading.isLoading}
        isRefreshing={wauLoading.isRefreshing}
        isError={wauQuery.isError}
        queryError={wauQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthMauTotal}
        formatValue={formatAuthMauValue}
        onRetry={handleRetryAll}
        docsHref={AUTH_DOCS_HREF}
      />

      <UsageTimeSeriesChartCard
        title="Daily active users"
        description={AUTH_DAU_DESCRIPTION}
        unitLabel="users"
        chartGradientId="usage-auth-dau-gradient"
        total={getAuthMauDisplayTotal(dauPoints)}
        changePercent={dauQuery.data?.changePercent ?? 0}
        chartPoints={dauPoints}
        isLoading={dauLoading.isLoading}
        isRefreshing={dauLoading.isRefreshing}
        isError={dauQuery.isError}
        queryError={dauQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthMauTotal}
        formatValue={formatAuthMauValue}
        onRetry={handleRetryAll}
        docsHref={AUTH_DOCS_HREF}
      />

      <UsageTimeSeriesChartCard
        title="OTP attempts"
        description={AUTH_OTP_DESCRIPTION}
        unitLabel="attempts"
        chartGradientId="usage-auth-otp-gradient"
        monitorMetric="auth.method.phone"
        total={sumUsageChartPoints(otpPoints)}
        changePercent={otpQuery.data?.changePercent ?? 0}
        chartPoints={otpPoints}
        isLoading={otpLoading.isLoading}
        isRefreshing={otpLoading.isRefreshing}
        isError={otpQuery.isError}
        queryError={otpQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthOtpTotal}
        formatValue={formatAuthOtpValue}
        onRetry={handleRetryAll}
        docsHref={AUTH_DOCS_HREF}
      />

      <UsageTimeSeriesChartCard
        title="Sign-ups"
        description={AUTH_SIGNUPS_DESCRIPTION}
        unitLabel="users"
        chartGradientId="usage-auth-signups-gradient"
        monitorMetric="users"
        total={getAuthSignupsDisplayTotal(signupsPoints)}
        changePercent={signupsQuery.data?.changePercent ?? 0}
        chartPoints={signupsPoints}
        isLoading={signupsLoading.isLoading}
        isRefreshing={signupsLoading.isRefreshing}
        isError={signupsQuery.isError}
        queryError={signupsQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthSignupsTotal}
        formatValue={formatAuthSignupsValue}
        onRetry={handleRetryAll}
        docsHref={AUTH_DOCS_HREF}
      />
    </div>
  )
}
