import type { Models } from '@appwrite.io/console'

/**
 * Gauges stored in thousandths, because usage values are integers and a rate
 * such as 0.2 IOPS would otherwise round to zero.
 */
export const MILLI_GAUGE_METRICS: ReadonlySet<string> = new Set([
  'dedicatedDatabases.qps',
  'dedicatedDatabases.iopsRead',
  'dedicatedDatabases.iopsWrite',
])

const MILLI = 1000

export function scaleGaugeValue(metric: string, value: number): number {
  return MILLI_GAUGE_METRICS.has(metric) ? value / MILLI : value
}

export function scaleGaugeList<T extends Models.UsageGaugeList>(list: T): T {
  return {
    ...list,
    metrics: (list.metrics ?? []).map((entry) =>
      MILLI_GAUGE_METRICS.has(entry.metric)
        ? {
            ...entry,
            points: (entry.points ?? []).map((point) => ({
              ...point,
              value: scaleGaugeValue(entry.metric, point.value),
            })),
          }
        : entry,
    ),
  }
}
