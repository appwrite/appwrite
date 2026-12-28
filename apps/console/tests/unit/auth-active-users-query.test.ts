import { describe, expect, test } from 'bun:test'
import type { Query } from '@tanstack/react-query'
import { authMauChartQueryOptions } from '@/lib/react-query/hooks/usage-events'
import {
  AUTH_DAU_GAUGE_METRIC,
  AUTH_MAU_GAUGE_METRIC,
  type AuthActiveUsersGaugeMetric,
  type AuthUsageChartOverview,
} from '@/lib/usage/auth-usage'

const lastWeek = {
  from: new Date('2026-11-30T00:00:00Z'),
  to: new Date('2026-12-07T00:00:00Z'),
}
const lastMonth = {
  from: new Date('2026-11-07T00:00:00Z'),
  to: new Date('2026-12-07T00:00:00Z'),
}

const monthlySeries: AuthUsageChartOverview = {
  changePercent: 0,
  chartPoints: [
    { date: '2026-12-07', day: new Date('2026-12-07T00:00:00Z'), total: 25 },
  ],
}

function options(
  metric: AuthActiveUsersGaugeMetric,
  dateRange: typeof lastWeek,
) {
  return authMauChartQueryOptions(
    'project',
    dateRange,
    undefined,
    undefined,
    undefined,
    undefined,
    metric,
  )
}

function placeholderAfter(
  previous: ReturnType<typeof options>,
  next: ReturnType<typeof options>,
) {
  const placeholderData = next.placeholderData as (
    previousData: AuthUsageChartOverview | undefined,
    previousQuery: Query<AuthUsageChartOverview> | undefined,
  ) => AuthUsageChartOverview | undefined

  return placeholderData(monthlySeries, {
    queryKey: previous.queryKey,
  } as unknown as Query<AuthUsageChartOverview>)
}

describe('active users chart placeholder', () => {
  test('drops the monthly series when switching to daily', () => {
    expect(
      placeholderAfter(
        options(AUTH_MAU_GAUGE_METRIC, lastWeek),
        options(AUTH_DAU_GAUGE_METRIC, lastWeek),
      ),
    ).toBeUndefined()
  })

  test('keeps the series when only the range changes', () => {
    expect(
      placeholderAfter(
        options(AUTH_MAU_GAUGE_METRIC, lastWeek),
        options(AUTH_MAU_GAUGE_METRIC, lastMonth),
      ),
    ).toBe(monthlySeries)
  })
})
