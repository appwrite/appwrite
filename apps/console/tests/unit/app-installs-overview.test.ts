import { describe, expect, test } from 'bun:test'
import type { Models } from '@appwrite.io/console'
import { toAppInstallsOverview } from '@/lib/usage/apps-usage'

const DAYS = ['2026-12-01', '2026-12-02', '2026-12-03'].map(
  (day) => `${day}T00:00:00.000+00:00`,
)

function usage(installations: number[], users: number[]): Models.UsageApp {
  const metrics = (values: number[]): Models.Metric[] =>
    values.map((value, index) => ({ value, date: DAYS[index] }))
  return {
    range: '30d',
    installationsTotal: installations.at(-1) ?? 0,
    usersTotal: users.at(-1) ?? 0,
    installations: metrics(installations),
    users: metrics(users),
  }
}

describe('toAppInstallsOverview', () => {
  test('starts the chart at the first install', () => {
    const overview = toAppInstallsOverview(usage([0, 2, 3], [0, 395, 397]))

    expect(overview.chartPoints.map((point) => point.date)).toEqual(
      DAYS.slice(1),
    )
    expect(overview.chartPoints.map((point) => point.total)).toEqual([397, 400])
    expect(overview.changePercent).toBe(0.8)
  })

  test('keeps every bucket when the app has no installs', () => {
    const overview = toAppInstallsOverview(usage([0, 0, 0], [0, 0, 0]))

    expect(overview.chartPoints).toHaveLength(3)
    expect(overview.changePercent).toBe(0)
  })
})
