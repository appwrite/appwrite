'use client'

import { useEffect, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import type { DateRange } from 'react-day-picker'
import type { UsageChartInterval } from '@/lib/usage/chart-interval'
import {
  AUTH_DAU_DESCRIPTION,
  AUTH_DAU_GAUGE_METRIC,
  AUTH_DOCS_HREF,
  AUTH_EMAIL_DESCRIPTION,
  AUTH_MAU_DESCRIPTION,
  AUTH_MAU_GAUGE_METRIC,
  AUTH_OTP_DESCRIPTION,
  AUTH_SIGNUPS_DESCRIPTION,
  AUTH_WAU_DESCRIPTION,
  AUTH_WAU_GAUGE_METRIC,
  type AuthActiveUsersGaugeMetric,
  formatAuthEmailTotal,
  formatAuthEmailValue,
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
  useProjectAuthEmailChart,
  useProjectAuthMauChart,
  useProjectAuthOtpChart,
  useProjectAuthSignupsChart,
} from '@/lib/react-query/hooks'
import { useRefresh } from '@/components/global/shared/RefreshContext'
import { UsageTimeSeriesChartCard } from './_components/UsageTimeSeriesChartCard'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const AUTH_USAGE_ERROR = {
  title: "Couldn't load auth usage",
  message:
    "We couldn't fetch usage data from the server. Check your connection and try again.",
} as const

const TOGGLE_ITEM_CLASS =
  'h-full min-w-[3rem] px-3 text-[12px] font-medium text-muted-foreground hover:text-foreground data-[state=on]:bg-secondary data-[state=on]:text-secondary-foreground'

const ACTIVE_USERS_PERIODS: {
  metric: AuthActiveUsersGaugeMetric
  label: string
  title: string
  description: string
}[] = [
  {
    metric: AUTH_DAU_GAUGE_METRIC,
    label: 'Daily active',
    title: 'Daily active users',
    description: AUTH_DAU_DESCRIPTION,
  },
  {
    metric: AUTH_WAU_GAUGE_METRIC,
    label: 'Weekly active',
    title: 'Weekly active users',
    description: AUTH_WAU_DESCRIPTION,
  },
  {
    metric: AUTH_MAU_GAUGE_METRIC,
    label: 'Monthly active',
    title: 'Monthly active users',
    description: AUTH_MAU_DESCRIPTION,
  },
]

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

  const t = useT()
  const [activeMetric, setActiveMetric] =
    useState<AuthActiveUsersGaugeMetric>(AUTH_MAU_GAUGE_METRIC)
  const activePeriod =
    ACTIVE_USERS_PERIODS.find((period) => period.metric === activeMetric) ??
    ACTIVE_USERS_PERIODS[2]

  const activeQuery = useProjectAuthMauChart(
    projectId,
    dateRange,
    true,
    chartInterval,
    activeMetric,
  )
  const otpQuery = useProjectAuthOtpChart(
    projectId,
    dateRange,
    true,
    chartInterval,
  )
  const emailQuery = useProjectAuthEmailChart(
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

  const activePoints = activeQuery.isError
    ? []
    : (activeQuery.data?.chartPoints ?? [])
  const otpPoints = otpQuery.isError ? [] : (otpQuery.data?.chartPoints ?? [])
  const emailPoints = emailQuery.isError
    ? []
    : (emailQuery.data?.chartPoints ?? [])
  const signupsPoints = signupsQuery.isError
    ? []
    : (signupsQuery.data?.chartPoints ?? [])

  const activeLoading = getUsageChartLoadingProps(activeQuery, activePoints)
  const otpLoading = getUsageChartLoadingProps(otpQuery, otpPoints)
  const emailLoading = getUsageChartLoadingProps(emailQuery, emailPoints)
  const signupsLoading = getUsageChartLoadingProps(signupsQuery, signupsPoints)

  return (
    <div className="space-y-6">
      <UsageTimeSeriesChartCard
        title={activePeriod.title}
        description={activePeriod.description}
        unitLabel="users"
        chartGradientId="usage-auth-active-users-gradient"
        monitorMetric={
          activeMetric === AUTH_MAU_GAUGE_METRIC ? 'users.mau' : undefined
        }
        total={getAuthMauDisplayTotal(activePoints)}
        changePercent={activeQuery.data?.changePercent ?? 0}
        chartPoints={activePoints}
        isLoading={activeLoading.isLoading}
        isRefreshing={activeLoading.isRefreshing}
        isError={activeQuery.isError}
        queryError={activeQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthMauTotal}
        formatValue={formatAuthMauValue}
        onRetry={handleRetryAll}
        docsHref={AUTH_DOCS_HREF}
        headerAction={
          <ToggleGroup
            type="single"
            variant="outline"
            value={activeMetric}
            onValueChange={(next) => {
              if (next) setActiveMetric(next as AuthActiveUsersGaugeMetric)
            }}
            className="h-8 shrink-0 gap-0"
            aria-label={t('Active users period')}
          >
            {ACTIVE_USERS_PERIODS.map((period, index) => (
              <ToggleGroupItem
                key={period.metric}
                value={period.metric}
                className={cn(
                  TOGGLE_ITEM_CLASS,
                  '!rounded-none shadow-none',
                  index === 0 && '!rounded-s-md',
                  index === ACTIVE_USERS_PERIODS.length - 1 && '!rounded-e-md',
                  index !== 0 && '!border-s-0',
                )}
              >
                {t(period.label)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        }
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
        title="Emails sent"
        description={AUTH_EMAIL_DESCRIPTION}
        unitLabel="emails"
        chartGradientId="usage-auth-email-gradient"
        total={sumUsageChartPoints(emailPoints)}
        changePercent={emailQuery.data?.changePercent ?? 0}
        chartPoints={emailPoints}
        isLoading={emailLoading.isLoading}
        isRefreshing={emailLoading.isRefreshing}
        isError={emailQuery.isError}
        queryError={emailQuery.error}
        errorTitle={AUTH_USAGE_ERROR.title}
        errorMessage={AUTH_USAGE_ERROR.message}
        formatTotal={formatAuthEmailTotal}
        formatValue={formatAuthEmailValue}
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
