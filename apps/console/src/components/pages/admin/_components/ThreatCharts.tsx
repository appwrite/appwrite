import { useQuery } from '@tanstack/react-query'
import {
  THREAT_DAYS,
  THREAT_HOURS,
  adminThreatCountsQueryOptions,
  type AdminDailyCount,
  type AdminThreatFilters,
} from '@/lib/react-query/hooks/admin'
import { DailyChart } from './Usage'

/** Short and few-labelled: two fit side by side over the list. */
const CHART_HEIGHT = 120
const MAX_TICKS = 5

function total(points: AdminDailyCount[] = []) {
  return points.reduce((sum, point) => sum + point.count, 0).toLocaleString()
}

/**
 * Threats reported each day and each hour. They follow the list's filters
 * except its status: a threat counts when it came in, resolved since or not.
 */
export function ThreatCharts({ filters }: { filters: Omit<AdminThreatFilters, 'status'> }) {
  const { data, isError } = useQuery(adminThreatCountsQueryOptions(filters))
  return (
    <div className="grid shrink-0 gap-4 border-b border-border p-4 @2xl/admin:grid-cols-2">
      <DailyChart
        title="Threats per day"
        description={`Last ${THREAT_DAYS} days, every status`}
        unit="threats"
        points={data?.days}
        isError={isError}
        summary={`${total(data?.days)} in ${THREAT_DAYS} days`}
        height={CHART_HEIGHT}
        maxTicks={MAX_TICKS}
      />
      <DailyChart
        hourly
        title="Threats per hour"
        description={`Last ${THREAT_HOURS} hours, every status`}
        unit="threats"
        points={data?.hours}
        isError={isError}
        summary={`${total(data?.hours)} in ${THREAT_HOURS} hours`}
        height={CHART_HEIGHT}
        maxTicks={MAX_TICKS}
      />
    </div>
  )
}
