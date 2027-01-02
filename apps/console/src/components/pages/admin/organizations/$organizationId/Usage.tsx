import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import { Activity, Boxes, ChevronRight } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { buildOrganizationUsageCategoriesFromAggregation } from '@/lib/billing/project-breakdown-resources'
import { getUsageLimits, type UsageLimit } from '@/lib/billing/usage-limits'
import {
  adminOrganizationAggregationsQueryOptions,
  adminOrganizationUsageQueryOptions,
  type AdminOrganizationUsage,
} from '@/lib/react-query/hooks/admin'
import { mbSecondsToGbHours } from '@/lib/usage/format-metric'
import { AdminTable, useAdminPaging, type AdminColumn } from '../../_components/AdminTable'
import { EntityLink, Money, Panel, PlanBadge, useAdminNames } from '../../_components/Cells'
import { SectionPane } from '../../_components/EntityShell'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../../_components/Pane'
import {
  DailyChart,
  dailySeries,
  formatUsage,
  sumMetric,
  UsageFigures,
  UsageLimitRows,
  type UsageFigure,
  type UsageFormat,
} from '../../_components/Usage'
import { useAdminSearch } from '../../_components/use-admin-search'

const DAY_MS = 24 * 60 * 60 * 1000

/** Days a cycle chart spans when the organization has no cycle start. */
const FALLBACK_DAYS = 30

/**
 * Columns a narrow pane drops. These tables sit inside the scrolling pane,
 * so they must not scroll sideways: a sideways scroller there catches
 * trackpad swipes that start slightly diagonal.
 */
const MEDIUM = 'hidden @2xl/admin:table-cell'
const WIDE = 'hidden @3xl/admin:table-cell'

/** Limits the Overview lists: the ones closest to being reached. */
const SUMMARY_LIMITS = 4

/**
 * The organization's usage in its current billing cycle, read through the
 * Console API as `actor` (its owner). The Overview and the Usage page share it.
 */
function useOrganizationUsage(
  organization: Models.Organization | undefined,
  actor: Models.Membership | undefined,
) {
  return useQuery(
    adminOrganizationUsageQueryOptions(
      organization?.$id ?? '',
      // Wait for the organization: its aggregation is part of the read.
      organization ? actor?.userId : undefined,
      organization?.billingAggregationId,
    ),
  )
}

function figures(usage: Models.UsageOrganization | null | undefined): UsageFigure[] {
  const value = (read: (u: Models.UsageOrganization) => number) =>
    usage === undefined ? undefined : usage === null ? null : read(usage)
  const figure = (label: string, format: UsageFormat, read: (u: Models.UsageOrganization) => number) => ({
    label,
    format,
    value: value(read),
  })
  return [
    figure('Bandwidth', 'bytes', (u) => sumMetric(u.bandwidth)),
    figure('Executions', 'count', (u) => u.executionsTotal),
    figure('Compute', 'gbHours', (u) =>
      mbSecondsToGbHours(u.executionsMBSecondsTotal + u.buildsMBSecondsTotal),
    ),
    figure('Database reads', 'count', (u) => u.databasesReadsTotal),
    figure('Database writes', 'count', (u) => u.databasesWritesTotal),
    figure('Storage', 'bytes', (u) => u.storageTotal),
    figure('Users', 'count', (u) => u.usersTotal),
    figure('Realtime messages', 'count', (u) => u.realtimeMessagesTotal),
    figure('Phone OTPs', 'count', (u) => u.authPhoneTotal),
    // Cloud added this total after the SDK models were generated.
    figure('Auth emails', 'count', (u) => (u as { authEmailTotal?: number }).authEmailTotal ?? 0),
    figure('Image transforms', 'count', (u) => u.imageTransformationsTotal),
  ]
}

/** Usage against what the plan includes, closest to the limit first. */
function limits(organization: Models.Organization, data: AdminOrganizationUsage | undefined): UsageLimit[] {
  if (!data?.plan) return []
  const projectsLimit = Number(
    data.plan.addons?.projects?.limit ?? data.plan.addons?.projects?.planIncluded,
  )
  return getUsageLimits([
    {
      resourceId: 'projects',
      name: 'Projects',
      usage: organization.projects.length,
      limit: Number.isFinite(projectsLimit) ? projectsLimit : null,
      formatType: 'number',
    },
    ...buildOrganizationUsageCategoriesFromAggregation(
      data.aggregation?.resources,
      data.plan,
    ).flatMap((category) => category.resources),
  ])
}

/** The cycle so far: its start, and how many UTC days it has run. */
function cycle(organization: Models.Organization) {
  const start = organization.billingCurrentInvoiceDate
  if (!start) {
    return {
      from: new Date(Date.now() - (FALLBACK_DAYS - 1) * DAY_MS).toISOString(),
      days: FALLBACK_DAYS,
    }
  }
  const from = new Date(start)
  from.setUTCHours(0, 0, 0, 0)
  const days = Math.min(Math.max(Math.floor((Date.now() - from.getTime()) / DAY_MS) + 1, 1), 62)
  return { from: from.toISOString(), days }
}

function cycleLabel(organization: Models.Organization) {
  const date = (value: string) =>
    new Date(value).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
  const from = organization.billingCurrentInvoiceDate
  const to = organization.billingNextInvoiceDate
  return from && to ? `${date(from)} – ${date(to)}` : 'This billing cycle'
}

function actorName(actor: Models.Membership) {
  return actor.userName || actor.userEmail || actor.userId
}

const CHARTS: {
  title: string
  unit: string
  format: UsageFormat
  points: (u: Models.UsageOrganization) => Models.Metric[]
}[] = [
  { title: 'Bandwidth', unit: 'bandwidth', format: 'bytes', points: (u) => u.bandwidth },
  { title: 'Executions', unit: 'executions', format: 'count', points: (u) => u.executions },
  { title: 'Database reads', unit: 'reads', format: 'count', points: (u) => u.databasesReads },
  { title: 'Database writes', unit: 'writes', format: 'count', points: (u) => u.databasesWrites },
]

type ProjectUsage = Models.UsageOrganizationProject & { $id: string }

/** An organization's usage this cycle: totals, plan limits, days, projects and past cycles. */
export function Usage({
  organizationId,
  organization,
  actor,
  actorPending,
}: {
  organizationId: string
  organization: Models.Organization | undefined
  actor: Models.Membership | undefined
  actorPending: boolean
}) {
  const navigate = useNavigate()
  const { openAction } = useAdminSearch()
  const query = useOrganizationUsage(organization, actor)
  const usage = query.data?.usage
  const span = organization ? cycle(organization) : undefined
  const planLimits = organization ? limits(organization, query.data) : []

  const [projectPaging, setProjectPaging] = useAdminPaging(['usage-projects', organizationId])
  const projects = useQuery({
    ...adminOrganizationUsageQueryOptions(
      organizationId,
      organization ? actor?.userId : undefined,
      organization?.billingAggregationId,
    ),
    select: (data) => {
      const rows = [...(data.usage?.projects ?? [])]
        .sort((a, b) => b.bandwidth - a.bandwidth || b.executions - a.executions)
        .map((project): ProjectUsage => ({ ...project, $id: project.projectId }))
      const start = (projectPaging.page - 1) * projectPaging.limit
      return { items: rows.slice(start, start + projectPaging.limit), total: rows.length }
    },
  })
  const names = useAdminNames({
    projects: (projects.data?.items ?? []).map((row) => ({
      organizationId,
      projectId: row.projectId,
    })),
  })
  const projectColumns: AdminColumn<ProjectUsage>[] = [
    {
      key: 'project',
      header: 'Project',
      cell: (row) => (
        <EntityLink
          entity={{
            kind: 'project',
            id: row.projectId,
            name: names.project(row.projectId),
            organizationId,
            blocked: names.blocked.project(row.projectId),
          }}
        />
      ),
    },
    { key: 'bandwidth', header: 'Bandwidth', cell: (row) => formatUsage(row.bandwidth, 'bytes') },
    { key: 'executions', header: 'Executions', cell: (row) => formatUsage(row.executions, 'count') },
    {
      key: 'compute',
      header: 'Compute',
      className: WIDE,
      cell: (row) =>
        formatUsage(mbSecondsToGbHours(row.executionsMBSeconds + row.buildsMBSeconds), 'gbHours'),
    },
    {
      key: 'database',
      header: 'Reads / writes',
      className: WIDE,
      cell: (row) =>
        `${formatUsage(row.databasesReads, 'count')} / ${formatUsage(row.databasesWrites, 'count')}`,
    },
    { key: 'storage', header: 'Storage', className: MEDIUM, cell: (row) => formatUsage(row.storage, 'bytes') },
    { key: 'users', header: 'Users', className: MEDIUM, cell: (row) => formatUsage(row.users, 'count') },
  ]

  const [periodPaging, setPeriodPaging] = useAdminPaging(['usage-periods', organizationId])
  const periods = useQuery(adminOrganizationAggregationsQueryOptions(organizationId, periodPaging))
  const periodColumns: AdminColumn<Models.AggregationTeam>[] = [
    {
      key: 'period',
      header: 'Period',
      cell: (a) => (
        <span className="text-[13px]">
          {new Date(a.from).toLocaleDateString()} – {new Date(a.to).toLocaleDateString()}
        </span>
      ),
    },
    { key: 'plan', header: 'Plan', cell: (a) => <PlanBadge plan={a.plan} /> },
    { key: 'amount', header: 'Amount', cell: (a) => <Money amount={a.amount} /> },
    { key: 'executions', header: 'Executions', className: MEDIUM, cell: (a) => formatUsage(a.usageExecutions, 'count') },
    { key: 'bandwidth', header: 'Bandwidth', cell: (a) => formatUsage(a.usageBandwidth, 'bytes') },
    { key: 'storage', header: 'Storage', className: MEDIUM, cell: (a) => formatUsage(a.usageStorage, 'bytes') },
    { key: 'users', header: 'Users', className: WIDE, cell: (a) => formatUsage(a.usageUsers, 'count') },
  ]

  const unreadable = !actor && !actorPending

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
        <PaneToolbar
          onReload={() => {
            void query.refetch()
            void periods.refetch()
          }}
          isReloading={query.isFetching || periods.isFetching}
        >
          <p className="min-w-0 truncate text-[13px] text-muted-foreground">
            {organization ? cycleLabel(organization) : 'This billing cycle'}
            {actor ? `, read as ${actorName(actor)}` : ''}.
          </p>
        </PaneToolbar>
      }
    >
      <div className="space-y-4 p-4">
        {unreadable ? (
          <p className="rounded-lg border border-border bg-muted/30 px-4 py-3 text-[13px] text-muted-foreground">
            This cycle&apos;s usage is read as a member of the organization, and it has no
            confirmed member. Past cycles are below.
          </p>
        ) : (
          <>
            <UsageFigures figures={figures(usage)} isError={query.isError} />
            {planLimits.length ? (
              <Panel
                title="Plan limits"
                description={`What ${query.data?.plan?.name ?? 'the plan'} includes, closest to the limit first`}
              >
                <UsageLimitRows limits={planLimits} columns={2} />
              </Panel>
            ) : null}
            <div className="grid gap-4 @3xl/admin:grid-cols-2">
              {CHARTS.map((chart) => {
                const points =
                  usage && span ? dailySeries(span.from, span.days, chart.points(usage)) : undefined
                const total = points?.reduce((sum, point) => sum + point.count, 0) ?? 0
                return (
                  <DailyChart
                    key={chart.title}
                    title={chart.title}
                    description="Each day of the cycle"
                    unit={chart.unit}
                    format={chart.format}
                    points={points}
                    isError={query.isError || usage === null}
                    summary={`${formatUsage(total, chart.format)} this cycle`}
                  />
                )
              })}
            </div>
            <Panel
              flush
              title="Projects"
              description="Each project's share of this cycle, most bandwidth first"
            >
              <AdminTable
                query={projects}
                paging={projectPaging}
                onPagingChange={setProjectPaging}
                columns={projectColumns}
                itemLabel="projects"
                emptyIcon={Boxes}
                emptyTitle="No project usage"
                emptyDescription="Projects appear once they record usage in this cycle."
                onRowClick={(row) =>
                  void navigate({
                    to: '/admin/projects/$projectId',
                    params: { projectId: row.projectId },
                    search: { organizationId, section: 'usage' },
                  })
                }
              />
            </Panel>
          </>
        )}
        <Panel flush title="Billing periods" description="What each closed cycle aggregated">
          <AdminTable
            query={periods}
            paging={periodPaging}
            onPagingChange={setPeriodPaging}
            itemLabel="periods"
            emptyIcon={Activity}
            columns={periodColumns}
            emptyTitle="No usage recorded"
            emptyDescription="Usage appears once an aggregation has run."
          />
        </Panel>
      </div>
    </SectionPane>
  )
}

/** The organization's usage at a glance on its Overview; opens the Usage page. */
export function UsageSummary({
  organization,
  actor,
  actorPending,
}: {
  organization: Models.Organization
  actor: Models.Membership | undefined
  actorPending: boolean
}) {
  const { setSearch } = useAdminSearch()
  const query = useOrganizationUsage(organization, actor)
  const closest = limits(organization, query.data).slice(0, SUMMARY_LIMITS)
  const unreadable = !actor && !actorPending
  return (
    <Panel
      title="Usage"
      description={
        unreadable
          ? 'No confirmed member to read usage as'
          : `${cycleLabel(organization)}${actor ? `, read as ${actorName(actor)}` : ''}`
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
      <div className="space-y-5">
        <UsageFigures
          plain
          figures={figures(query.data?.usage)}
          isError={query.isError || unreadable}
        />
        {closest.length ? (
          <div className="space-y-3 border-t border-border pt-4">
            <p className="text-[12px] font-medium text-muted-foreground">Closest to the plan&apos;s limits</p>
            <UsageLimitRows limits={closest} columns={2} />
          </div>
        ) : null}
      </div>
    </Panel>
  )
}
