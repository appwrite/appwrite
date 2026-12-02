'use client'

import { useMemo, useState } from 'react'
import { subHours } from 'date-fns'
import { AppwriteException, UsageRange } from '@appwrite.io/console'
import { APPS_DOCS_HREF, formatAppsCount } from '@/lib/usage/apps-usage'
import { useOrganizationAppUsage } from '@/lib/react-query/hooks'
import { getUsageChartLoadingProps } from '@/lib/usage/usage-chart-loading'
import { UsageTimeSeriesChartCard } from '@/components/pages/projects/$projectId/usage/_components/UsageTimeSeriesChartCard'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

const TOGGLE_ITEM_CLASS =
  'h-full min-w-[3rem] px-3 text-[12px] font-medium text-muted-foreground hover:text-foreground data-[state=on]:bg-secondary data-[state=on]:text-secondary-foreground'

const RANGES: { value: UsageRange; label: string; hours: number }[] = [
  { value: UsageRange.TwentyFourHours, label: '24h', hours: 24 },
  { value: UsageRange.ThirtyDays, label: '30d', hours: 30 * 24 },
  { value: UsageRange.NinetyDays, label: '90d', hours: 90 * 24 },
]

/** One marketplace app's installs over the chosen range. */
export function InstallsChart({ appId }: { appId: string }) {
  const t = useT()
  const [range, setRange] = useState(UsageRange.ThirtyDays)
  const dateRange = useMemo(() => {
    const to = new Date()
    const hours = RANGES.find((option) => option.value === range)?.hours ?? 0
    return { from: subHours(to, hours), to }
  }, [range])
  const query = useOrganizationAppUsage(appId, range)
  const points = query.isError ? [] : (query.data?.chartPoints ?? [])
  const loading = getUsageChartLoadingProps(query, points)
  // Only one region records app usage, so retrying elsewhere never helps.
  const regionUnsupported =
    query.error instanceof AppwriteException &&
    query.error.type === 'app_usage_region_unsupported'

  return (
    <div className="space-y-3">
      <div className="flex justify-end">
        <ToggleGroup
          type="single"
          variant="outline"
          value={range}
          onValueChange={(next) => {
            if (next) setRange(next as UsageRange)
          }}
          className="h-9 gap-0"
          aria-label={t('Date range')}
        >
          {RANGES.map((option, index) => (
            <ToggleGroupItem
              key={option.value}
              value={option.value}
              className={cn(
                TOGGLE_ITEM_CLASS,
                '!rounded-none shadow-none',
                index === 0 && '!rounded-s-md',
                index === RANGES.length - 1 && '!rounded-e-md',
                index !== 0 && '!border-s-0',
              )}
            >
              {t(option.label)}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </div>
      <UsageTimeSeriesChartCard
        title="Installs"
        description="Organizations that installed this app plus users who authorized it."
        unitLabel="installs"
        chartGradientId={`org-app-installs-${appId}`}
        total={query.isError ? 0 : (query.data?.total ?? 0)}
        changePercent={query.data?.changePercent ?? 0}
        changeComparison="since start of range"
        chartPoints={points}
        isLoading={loading.isLoading}
        isRefreshing={loading.isRefreshing}
        isError={query.isError}
        error={query.error}
        errorTitle={
          regionUnsupported
            ? "Installs aren't available in this region"
            : "Couldn't load installs"
        }
        errorMessage={
          regionUnsupported
            ? 'App usage is only available in the Frankfurt region.'
            : "We couldn't fetch usage data from the server. Check your connection and try again."
        }
        formatTotal={formatAppsCount}
        formatValue={formatAppsCount}
        onRetry={regionUnsupported ? undefined : () => void query.refetch()}
        docsHref={APPS_DOCS_HREF}
        dateRange={dateRange}
        chartInterval={range === UsageRange.TwentyFourHours ? '1h' : '1d'}
      />
    </div>
  )
}
