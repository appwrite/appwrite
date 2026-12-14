import { useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { ChevronRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  adminProjectUsageQueryOptions,
  type AdminProjectUsage,
} from '@/lib/react-query/hooks/admin'
import { AUTH_USERS_GAUGE_METRIC } from '@/lib/usage/auth-usage'
import { BANDWIDTH_EVENT_METRICS } from '@/lib/usage/bandwidth-events'
import {
  DATABASE_READS_EVENT_METRICS,
  DATABASE_WRITES_EVENT_METRICS,
} from '@/lib/usage/database-usage'
import { EXECUTIONS_EVENT_METRICS } from '@/lib/usage/executions-events'
import { mbSecondsToGbHours } from '@/lib/usage/format-metric'
import { GB_HOURS_MB_SECONDS_METRICS } from '@/lib/usage/gb-hours-events'
import { MESSAGING_MESSAGES_SENT_EVENT_METRIC } from '@/lib/usage/messaging-usage'
import { REALTIME_MESSAGES_EVENT_METRIC } from '@/lib/usage/realtime-usage'
import { REQUESTS_EVENT_METRICS } from '@/lib/usage/requests-events'
import { STORAGE_GAUGE_METRIC } from '@/lib/usage/storage-usage'
import { AdminError } from '../../_components/AdminTable'
import { Panel } from '../../_components/Cells'
import { SectionPane } from '../../_components/EntityShell'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../../_components/Pane'
import {
  DailyChart,
  dailySeries,
  formatUsage,
  UsageFigures,
  type DailyPoint,
  type UsageFigure,
  type UsageFormat,
} from '../../_components/Usage'
import { useAdminSearch } from '../../_components/use-admin-search'

const DAYS = 30

type Series = {
  label: string
  /** What the chart shows, for its error. */
  unit: string
  format: UsageFormat
  metrics: readonly string[]
  /** A gauge: the level at the end of each day, not what happened in it. */
  level?: boolean
  scale?: (value: number) => number
}

/** What a project's Usage page charts, in order; the Overview shows the same. */
const SERIES: Series[] = [
  { label: 'Requests', unit: 'requests', format: 'count', metrics: REQUESTS_EVENT_METRICS },
  { label: 'Bandwidth', unit: 'bandwidth', format: 'bytes', metrics: BANDWIDTH_EVENT_METRICS },
  { label: 'Executions', unit: 'executions', format: 'count', metrics: EXECUTIONS_EVENT_METRICS },
  {
    label: 'Compute',
    unit: 'compute',
    format: 'gbHours',
    metrics: GB_HOURS_MB_SECONDS_METRICS,
    scale: mbSecondsToGbHours,
  },
  { label: 'Database reads', unit: 'reads', format: 'count', metrics: DATABASE_READS_EVENT_METRICS },
  { label: 'Database writes', unit: 'writes', format: 'count', metrics: DATABASE_WRITES_EVENT_METRICS },
  {
    label: 'Realtime messages',
    unit: 'realtime messages',
    format: 'count',
    metrics: [REALTIME_MESSAGES_EVENT_METRIC],
  },
  {
    label: 'Messages sent',
    unit: 'messages',
    format: 'count',
    metrics: [MESSAGING_MESSAGES_SENT_EVENT_METRIC],
  },
  { label: 'Users', unit: 'users', format: 'count', metrics: [AUTH_USERS_GAUGE_METRIC], level: true },
  { label: 'Storage', unit: 'storage', format: 'bytes', metrics: [STORAGE_GAUGE_METRIC], level: true },
]

const EVENT_METRICS = SERIES.filter((s) => !s.level).flatMap((s) => s.metrics)
const GAUGE_METRICS = SERIES.filter((s) => s.level).flatMap((s) => s.metrics)

/**
 * The project's last 30 days, read through its own usage API as `actor`
 * (the organization's owner). The Overview and the Usage page share it.
 */
function useProjectUsage(projectId: string, region: string | undefined, actor: string | undefined) {
  return useQuery(
    adminProjectUsageQueryOptions({
      projectId,
      region,
      actorId: actor,
      metrics: EVENT_METRICS,
      gauges: GAUGE_METRICS,
      days: DAYS,
    }),
  )
}

type Chart = Series & {
  points: DailyPoint[]
  /** Summed over the window, or the latest level of a gauge. */
  value: number | null
}

function charts(usage: AdminProjectUsage): Chart[] {
  return SERIES.map((series) => {
    const source = series.level ? usage.gauges : usage.events
    const recorded = series.metrics.some((metric) => source.has(metric))
    const points = dailySeries(
      usage.from,
      DAYS,
      series.metrics.flatMap((metric) =>
        (source.get(metric) ?? []).map((point) => ({
          date: point.time,
          value: series.scale ? series.scale(point.value) : point.value,
        })),
      ),
      { level: series.level },
    )
    const value = series.level
      ? recorded
        ? (points.at(-1)?.count ?? 0)
        : null
      : points.reduce((sum, point) => sum + point.count, 0)
    return { ...series, points, value }
  })
}

function figures(usage: AdminProjectUsage | undefined): UsageFigure[] {
  const all = usage ? charts(usage) : undefined
  return SERIES.map((series, index) => ({
    label: series.label,
    format: series.format,
    value: all ? all[index]!.value : undefined,
    context: series.level ? 'Now' : undefined,
  }))
}

function actorName(actor: Models.Membership | undefined) {
  return actor ? actor.userName || actor.userEmail || actor.userId : undefined
}

/** Why a project's usage cannot be read, or nothing when it can. */
function NoActor({ pending }: { pending: boolean }) {
  if (pending) return null
  return (
    <p className="m-4 rounded-lg border border-border bg-muted/30 px-4 py-3 text-[13px] text-muted-foreground">
      Usage is read as a member of the organization, and it has no confirmed member.
    </p>
  )
}

/** A project's usage: totals, then a chart a metric, a bar a day. */
export function Usage({
  projectId,
  region,
  actor,
  actorPending,
}: {
  projectId: string
  region: string | undefined
  actor: Models.Membership | undefined
  actorPending: boolean
}) {
  const { openAction } = useAdminSearch()
  const query = useProjectUsage(projectId, region, actor?.userId)
  const usage = query.data
  const all = usage ? charts(usage) : undefined

  return (
    <SectionPane
      title="Usage"
      actions={
        <Button
          size="sm"
          variant="outline"
          className={PANE_BUTTON_CLASSNAME}
          onClick={() => openAction('aggregate')}
        >
          Recalculate
        </Button>
      }
      toolbar={
        <PaneToolbar onReload={() => void query.refetch()} isReloading={query.isFetching}>
          <p className="min-w-0 truncate text-[13px] text-muted-foreground">
            Last {DAYS} days, a bar a UTC day
            {actor ? `, read as ${actorName(actor)}` : ''}.
          </p>
        </PaneToolbar>
      }
    >
      {!actor ? (
        <NoActor pending={actorPending} />
      ) : query.isError ? (
        <AdminError error={query.error} />
      ) : (
        <div className="space-y-4 p-4">
          <UsageFigures figures={figures(usage)} isError={false} />
          <div className="grid gap-4 @3xl/admin:grid-cols-2">
            {SERIES.map((series, index) => {
              const chart = all?.[index]
              return (
                <DailyChart
                  key={series.label}
                  title={series.label}
                  description={series.level ? 'At the end of each day' : 'Each day'}
                  unit={series.unit}
                  format={series.format}
                  points={chart?.points}
                  isError={false}
                  summary={
                    chart?.value == null
                      ? 'Not recorded'
                      : `${formatUsage(chart.value, series.format)}${series.level ? ' now' : ` in ${DAYS} days`}`
                  }
                />
              )
            })}
          </div>
        </div>
      )}
    </SectionPane>
  )
}

/** The project's usage at a glance on its Overview; opens the Usage page. */
export function UsageSummary({
  projectId,
  region,
  actor,
  actorPending,
}: {
  projectId: string
  region: string | undefined
  actor: Models.Membership | undefined
  actorPending: boolean
}) {
  const { setSearch } = useAdminSearch()
  const query = useProjectUsage(projectId, region, actor?.userId)
  return (
    <Panel
      title="Usage"
      description={
        actor || actorPending
          ? `Last ${DAYS} days${actor ? `, read as ${actorName(actor)}` : ''}`
          : 'No confirmed member of the organization to read usage as'
      }
      action={
        <Button
          size="sm"
          variant="ghost"
          className="-me-2 h-7 shrink-0 gap-1 px-2 text-[13px]"
          onClick={() => setSearch({ section: 'usage' }, { replace: false })}
        >
          Open usage
          <ChevronRight className="size-3.5" />
        </Button>
      }
    >
      <UsageFigures
        plain
        figures={figures(query.data)}
        isError={query.isError || (!actor && !actorPending)}
      />
    </Panel>
  )
}
