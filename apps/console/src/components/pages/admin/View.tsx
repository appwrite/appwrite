import type { ReactNode } from 'react'
import {
  useQueries,
  useQuery,
  type UseQueryResult,
} from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { Query, type Models } from '@appwrite.io/console'
import { Boxes, ChevronRight } from 'lucide-react'
import {
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
} from 'recharts'
import {
  SeriesChartXAxis,
  UsageChartYAxis,
} from '@/components/global/shared/ChartXAxis'
import {
  RESOURCE_CARD_BASE_CLASSNAME,
  RESOURCE_CARD_INTERACTIVE_CLASSNAME,
} from '@/components/pages/projects/$projectId/shared/ResourceCard'
import { Skeleton } from '@/components/ui/skeleton'
import {
  adminCountQueryOptions,
  adminDailyCountsQueryOptions,
  adminRecentFailedPaymentsQueryOptions,
  adminRecentOpenThreatsQueryOptions,
  adminRecentOrganizationsQueryOptions,
  adminRecentUsersQueryOptions,
  adminSince,
  type AdminCountSource,
  type AdminDailyCount,
} from '@/lib/react-query/hooks/admin'
import { CHART_ANIMATION_DISABLED } from '@/lib/usage/chart-animation'
import { USAGE_CHART_MARGIN } from '@/lib/usage/chart-layout'
import { createCompactCountAxisTickFormatter } from '@/lib/usage/format-metric'
import { organizationBlockState, userBlockState } from '@/lib/admin/blocks'
import { adminEntityPath } from '@/lib/admin/entities'
import { cn } from '@/lib/utils'
import {
  BlockedBadge,
  EntityLink,
  IconTile,
  Money,
  RESOURCE_ICONS,
  Panel,
  PlanBadge,
  When,
  useAdminNames,
} from './_components/Cells'
import { useEntityMenu } from './_components/EntityMenu'
import { SectionPane } from './_components/EntityShell'
import { PaneToolbar } from './_components/Pane'
import { AdminContextMenu, type AdminMenu } from './_components/RowMenu'

/** Lists count at most this many records; a figure at the limit reads "5,000+". */
const COUNT_LIMIT = 5000

const DAYS = 14

const PLANS = [
  { tier: 'tier-0', paid: false },
  { tier: 'tier-1-1', paid: true },
  { tier: 'tier-1', paid: true },
  { tier: 'tier-2', paid: true },
  { tier: 'auto-1', paid: false },
] as const

function formatCount(value: number) {
  return value >= COUNT_LIMIT
    ? `${COUNT_LIMIT.toLocaleString()}+`
    : value.toLocaleString()
}

function useCount(source: AdminCountSource, queries: string[] = []) {
  return useQuery(adminCountQueryOptions(source, queries))
}

/**
 * The whole platform at a glance: sign-ups and new organizations, plans,
 * billing and trust and safety, and the newest records. Every figure opens
 * the list behind it.
 */
export function View() {
  const navigate = useNavigate()
  const week = adminSince(7)

  const signups = useQuery(adminDailyCountsQueryOptions('users', DAYS))
  const organizations = useQuery(
    adminDailyCountsQueryOptions('organizations', DAYS),
  )
  const planCounts = useQueries({
    queries: PLANS.map((plan) =>
      adminCountQueryOptions('organizations', [
        Query.equal('billingPlan', [plan.tier]),
      ]),
    ),
  })
  const plans = PLANS.map((plan, index) => ({
    ...plan,
    count: planCounts[index]!,
  }))
  const openThreats = useCount('threats', [Query.equal('status', ['open'])])
  const newThreats = useCount('threats', [Query.greaterThanEqual('$createdAt', week)])
  const blocks = useCount('blocks')
  const newBlocks = useCount('blocks', [Query.greaterThanEqual('$createdAt', week)])
  const failedPayments = useCount('payments', [
    Query.equal('status', ['failed']),
    Query.greaterThanEqual('$createdAt', week),
  ])
  const failedInvoices = useCount('invoices', [Query.equal('status', ['failed'])])
  const pendingInvoices = useCount('invoices', [Query.equal('status', ['pending'])])
  const activeCredits = useCount('credits', [Query.equal('status', ['active'])])

  const paid = plans.filter((plan) => plan.paid)
  const paidTotal = paid.every((plan) => plan.count.data !== undefined)
    ? paid.reduce((sum, plan) => sum + (plan.count.data ?? 0), 0)
    : undefined

  const queries = [
    signups,
    organizations,
    openThreats,
    newThreats,
    blocks,
    newBlocks,
    failedPayments,
    failedInvoices,
    pendingInvoices,
    activeCredits,
    ...plans.map((plan) => plan.count),
  ]
  const go = (to: string, search?: Record<string, string>) => () =>
    void navigate({ to, search })

  return (
    <SectionPane
      title="Dashboard"
      toolbar={
        <PaneToolbar
          onReload={() => queries.forEach((query) => void query.refetch())}
          isReloading={queries.some((query) => query.isFetching)}
        >
          <p className="text-[13px] text-muted-foreground">
            All of Cloud, in your time zone. Figures open the list behind them.
          </p>
        </PaneToolbar>
      }
    >
      <div className="space-y-4 p-4">
        <div className="grid gap-3 @2xl/admin:grid-cols-2 @5xl/admin:grid-cols-4">
          <Figure
            label="Sign-ups today"
            value={signups.data?.at(-1)?.count}
            isError={signups.isError}
            context={
              signups.data
                ? `${formatCount(signups.data.at(-2)?.count ?? 0)} yesterday`
                : undefined
            }
          />
          <Figure
            label="New organizations today"
            value={organizations.data?.at(-1)?.count}
            isError={organizations.isError}
            context={
              organizations.data
                ? `${formatCount(organizations.data.at(-2)?.count ?? 0)} yesterday`
                : undefined
            }
          />
          <Figure
            label="Paid organizations"
            value={paidTotal}
            isError={paid.some((plan) => plan.count.isError)}
            context="Start, Pro and Scale"
          />
          <Figure
            label="Open threats"
            value={openThreats.data}
            isError={openThreats.isError}
            context={
              newThreats.data !== undefined
                ? `${formatCount(newThreats.data)} reported in 7 days`
                : undefined
            }
            onOpen={go('/admin/threats')}
          />
        </div>

        <div className="grid gap-4 @3xl/admin:grid-cols-2">
          <DailyChart title="Sign-ups" unit="sign-ups" query={signups} />
          <DailyChart
            title="New organizations"
            unit="organizations"
            query={organizations}
          />
        </div>

        <div className="grid gap-4 @3xl/admin:grid-cols-2 @5xl/admin:grid-cols-3">
          <Panel title="Organizations by plan">
            <FigureRows
              rows={plans.map((plan) => ({
                label: <PlanBadge plan={plan.tier} />,
                query: plan.count,
              }))}
            />
          </Panel>
          <Panel title="Billing">
            <FigureRows
              rows={[
                {
                  label: 'Failed payments, 7 days',
                  query: failedPayments,
                  onOpen: go('/admin/payments', { status: 'failed' }),
                },
                {
                  label: 'Failed invoices',
                  query: failedInvoices,
                  onOpen: go('/admin/invoices', { status: 'failed' }),
                },
                {
                  label: 'Pending invoices',
                  query: pendingInvoices,
                  onOpen: go('/admin/invoices', { status: 'pending' }),
                },
                {
                  label: 'Active credits',
                  query: activeCredits,
                  onOpen: go('/admin/credits', { status: 'active' }),
                },
              ]}
            />
          </Panel>
          <Panel title="Trust and safety">
            <FigureRows
              rows={[
                {
                  label: 'Open threats',
                  query: openThreats,
                  onOpen: go('/admin/threats'),
                },
                {
                  label: 'Threats reported, 7 days',
                  query: newThreats,
                  onOpen: go('/admin/threats', { status: 'all' }),
                },
                { label: 'Blocks', query: blocks, onOpen: go('/admin/blocks') },
                {
                  label: 'Blocks set, 7 days',
                  query: newBlocks,
                  onOpen: go('/admin/blocks'),
                },
              ]}
            />
          </Panel>
        </div>

        <div className="grid gap-4 @3xl/admin:grid-cols-2">
          <NewestUsers />
          <NewestOrganizations />
          <LatestFailedPayments onOpen={go('/admin/payments', { status: 'failed' })} />
          <LatestOpenThreats onOpen={go('/admin/threats')} />
        </div>
      </div>
    </SectionPane>
  )
}

/** A headline figure; the value's box keeps its size while it loads. */
function Figure({
  label,
  value,
  isError,
  context,
  onOpen,
}: {
  label: string
  value: number | undefined
  isError: boolean
  context?: string
  onOpen?: () => void
}) {
  const body = (
    <>
      <span className="block text-[13px] text-muted-foreground">{label}</span>
      <span className="mt-1 flex h-8 items-center text-[24px] font-semibold tabular-nums text-foreground">
        {isError ? (
          <span className="text-muted-foreground">—</span>
        ) : value === undefined ? (
          <Skeleton className="h-6 w-16" />
        ) : (
          formatCount(value)
        )}
      </span>
      <span className="mt-0.5 block h-4 truncate text-[12px] text-muted-foreground">
        {context}
      </span>
    </>
  )
  const className = cn(RESOURCE_CARD_BASE_CLASSNAME, 'block px-5 py-4 text-start')
  return onOpen ? (
    <button
      type="button"
      onClick={onOpen}
      className={cn(className, RESOURCE_CARD_INTERACTIVE_CLASSNAME, 'cursor-pointer')}
    >
      {body}
    </button>
  ) : (
    <div className={className}>{body}</div>
  )
}

/** Label and count rows; a row with `onOpen` opens its list. */
function FigureRows({
  rows,
}: {
  rows: {
    label: ReactNode
    query: UseQueryResult<number>
    onOpen?: () => void
  }[]
}) {
  return (
    <ul className="-mx-2 -my-1">
      {rows.map((row, index) => {
        const value = row.query.isError ? (
          <span className="text-muted-foreground">—</span>
        ) : row.query.data === undefined ? (
          <Skeleton className="h-4 w-10" />
        ) : (
          formatCount(row.query.data)
        )
        const content = (
          <>
            <span className="min-w-0 flex-1 truncate text-[13px] text-muted-foreground">
              {row.label}
            </span>
            <span className="flex items-center gap-1 text-[13px] font-medium tabular-nums text-foreground">
              {value}
              {row.onOpen ? (
                <ChevronRight className="h-3.5 w-3.5 text-muted-foreground" />
              ) : (
                <span className="w-3.5" />
              )}
            </span>
          </>
        )
        return (
          <li key={index}>
            {row.onOpen ? (
              <button
                type="button"
                onClick={row.onOpen}
                className="flex h-9 w-full cursor-pointer items-center gap-3 rounded-md px-2 text-start hover:bg-accent"
              >
                {content}
              </button>
            ) : (
              <div className="flex h-9 items-center gap-3 px-2">{content}</div>
            )}
          </li>
        )
      })}
    </ul>
  )
}

const CHART_HEIGHT = 200

function dayLabel(day: string) {
  return new Date(day).toLocaleDateString(undefined, {
    month: 'short',
    day: 'numeric',
  })
}

/** Records created per day, one bar a day, today last. */
function DailyChart({
  title,
  unit,
  query,
}: {
  title: string
  unit: string
  query: UseQueryResult<AdminDailyCount[]>
}) {
  const points = query.data ?? []
  const total = points.reduce((sum, point) => sum + point.count, 0)
  const capped = points.some((point) => point.count >= COUNT_LIMIT)
  const labels = points.map((point) => dayLabel(point.day))

  return (
    <Panel
      title={title}
      description={`Each day, last ${DAYS} days`}
      action={
        <span className="flex h-5 items-center text-[13px] tabular-nums text-muted-foreground">
          {query.data ? (
            `${total.toLocaleString()}${capped ? '+' : ''} in ${DAYS} days`
          ) : (
            <Skeleton className="h-4 w-24" />
          )}
        </span>
      }
    >
      <div style={{ height: CHART_HEIGHT }}>
        {query.isError ? (
          <p className="flex h-full items-center justify-center text-[13px] text-muted-foreground">
            Could not load {unit}.
          </p>
        ) : !query.data ? (
          <Skeleton className="h-full w-full" />
        ) : (
          <ResponsiveContainer width="100%" height="100%">
            <BarChart data={points} margin={USAGE_CHART_MARGIN}>
              <CartesianGrid vertical={false} stroke="var(--border)" />
              <SeriesChartXAxis pointCount={points.length} labels={labels} />
              <UsageChartYAxis
                allowDecimals={false}
                tickFormatter={createCompactCountAxisTickFormatter(
                  Math.max(...points.map((point) => point.count), 1),
                )}
              />
              <Tooltip
                cursor={{ fill: 'var(--accent)' }}
                content={({ active, payload }) => {
                  const point = payload?.[0]?.payload as AdminDailyCount | undefined
                  if (!active || !point) return null
                  return (
                    <div className="rounded-lg border border-border bg-popover px-3 py-2.5">
                      <p className="mb-1 text-[12px] font-medium text-foreground">
                        {new Date(point.day).toLocaleDateString(undefined, {
                          weekday: 'short',
                          month: 'short',
                          day: 'numeric',
                        })}
                      </p>
                      <div className="flex items-center justify-between gap-6">
                        <span className="text-[11px] text-muted-foreground">
                          {title}
                        </span>
                        <span className="text-[12px] font-medium tabular-nums text-foreground">
                          {formatCount(point.count)}
                        </span>
                      </div>
                    </div>
                  )
                }}
              />
              <Bar
                dataKey="count"
                fill="var(--chart-brand)"
                radius={[4, 4, 0, 0]}
                maxBarSize={18}
                {...CHART_ANIMATION_DISABLED}
              />
            </BarChart>
          </ResponsiveContainer>
        )}
      </div>
    </Panel>
  )
}

const RECENT_ROWS = 5

/**
 * A short list of the newest records: five rows of fixed height, skeletons
 * of the same height while loading.
 */
function RecentList<T>({
  title,
  query,
  empty,
  row,
  menu,
  onOpen,
}: {
  title: string
  query: UseQueryResult<T[]>
  empty: string
  row: (item: T) => ReactNode
  /** The row's menu, on right-click. */
  menu: (item: T) => AdminMenu
  onOpen?: () => void
}) {
  return (
    <Panel
      title={title}
      action={
        onOpen ? (
          <button
            type="button"
            onClick={onOpen}
            className="link-neutral cursor-pointer text-[13px] hover:underline"
          >
            View all
          </button>
        ) : undefined
      }
    >
      <ul className="-my-1" style={{ minHeight: RECENT_ROWS * 52 }}>
        {query.isError ? (
          <li className="py-4 text-[13px] text-muted-foreground">Could not load.</li>
        ) : !query.data ? (
          Array.from({ length: RECENT_ROWS }, (_, index) => (
            <li key={index} className="flex h-[52px] items-center gap-4">
              <div className="flex-1 space-y-1.5">
                <Skeleton className="h-3.5 w-40" />
                <Skeleton className="h-3 w-28" />
              </div>
              <Skeleton className="h-3.5 w-20" />
            </li>
          ))
        ) : query.data.length === 0 ? (
          <li className="py-4 text-[13px] text-muted-foreground">{empty}</li>
        ) : (
          query.data.map((item, index) => (
            <AdminContextMenu key={index} menu={menu(item)}>
              <li className="flex h-[52px] items-center gap-4 border-b border-border/60 last:border-b-0">
                {row(item)}
              </li>
            </AdminContextMenu>
          ))
        )}
      </ul>
    </Panel>
  )
}

function NewestUsers() {
  const query = useQuery(adminRecentUsersQueryOptions())
  const entityMenu = useEntityMenu()
  return (
    <RecentList<Models.User>
      title="Newest users"
      query={query}
      empty="No users yet."
      menu={(user) =>
        entityMenu(
          { kind: 'user', id: user.$id, name: user.name || undefined },
          { values: [{ label: 'email', value: user.email }], json: () => user },
        )
      }
      row={(user) => (
        <>
          <EntityLink
            entity={{
              kind: 'user',
              id: user.$id,
              name: user.name || user.email || undefined,
              blocked: userBlockState(user),
            }}
            className="min-w-0 flex-1"
            withIcon
          />
          <span className="shrink-0 text-[12px] text-muted-foreground">
            <When date={user.registration || user.$createdAt} />
          </span>
        </>
      )}
    />
  )
}

function NewestOrganizations() {
  const query = useQuery(adminRecentOrganizationsQueryOptions())
  const entityMenu = useEntityMenu()
  return (
    <RecentList<Models.Organization>
      title="Newest organizations"
      query={query}
      empty="No organizations yet."
      menu={(org) =>
        entityMenu({ kind: 'organization', id: org.$id, name: org.name || undefined }, { json: () => org })
      }
      row={(org) => (
        <>
          <EntityLink
            entity={{
              kind: 'organization',
              id: org.$id,
              name: org.name || undefined,
              blocked: organizationBlockState(org),
            }}
            className="min-w-0 flex-1"
            withIcon
          />
          <PlanBadge plan={org.billingPlan} />
          <span className="w-20 shrink-0 text-end text-[12px] text-muted-foreground">
            <When date={org.$createdAt} />
          </span>
        </>
      )}
    />
  )
}

function LatestFailedPayments({ onOpen }: { onOpen: () => void }) {
  const query = useQuery(adminRecentFailedPaymentsQueryOptions())
  const names = useAdminNames({
    organizations: (query.data ?? []).map((payment) => payment.teamId),
  })
  const entityMenu = useEntityMenu()
  return (
    <RecentList<Models.Payment>
      title="Failed payments"
      query={query}
      empty="No failed payments."
      onOpen={onOpen}
      menu={(payment) =>
        entityMenu(
          { kind: 'organization', id: payment.teamId, name: names.organization(payment.teamId) },
          { values: [{ label: 'payment ID', value: payment.$id }, { label: 'invoice ID', value: payment.invoiceId }] },
        )
      }
      row={(payment) => (
        <>
          <EntityLink
            entity={{
              kind: 'organization',
              id: payment.teamId,
              name: names.organization(payment.teamId),
              blocked: names.blocked.organization(payment.teamId),
            }}
            className="min-w-0 flex-1"
            withIcon
          />
          <span className="shrink-0 text-[13px] text-foreground">
            <Money amount={payment.amount} currency={payment.currency} />
          </span>
          <span className="w-20 shrink-0 text-end text-[12px] text-muted-foreground">
            <When date={payment.date || payment.$createdAt} />
          </span>
        </>
      )}
    />
  )
}

function LatestOpenThreats({ onOpen }: { onOpen: () => void }) {
  const navigate = useNavigate()
  const query = useQuery(adminRecentOpenThreatsQueryOptions())
  const names = useAdminNames({
    projects: (query.data ?? []).map((threat) => ({
      organizationId: threat.teamId,
      projectId: threat.projectId,
    })),
  })
  return (
    <RecentList<Models.Threat>
      title="Open threats"
      query={query}
      empty="No open threats."
      onOpen={onOpen}
      menu={(threat) => ({
        noun: 'threat',
        tabs: [
          {
            label: 'Project',
            icon: Boxes,
            onSelect: () =>
              void navigate({
                href: adminEntityPath({ kind: 'project', id: threat.projectId, organizationId: threat.teamId }),
              }),
          },
        ],
        copy: {
          id: threat.$id,
          values: [
            { label: 'resource ID', value: threat.resourceId },
            { label: 'project ID', value: threat.projectId },
          ],
          json: () => threat,
        },
        href: `/admin/threats?status=all&threatId=${encodeURIComponent(threat.$id)}`,
      })}
      row={(threat) => (
        <>
          <IconTile icon={RESOURCE_ICONS[threat.resourceType] ?? Boxes} />
          <button
            type="button"
            onClick={() =>
              void navigate({ to: '/admin/threats', search: { threatId: threat.$id } })
            }
            className="min-w-0 flex-1 cursor-pointer text-start"
          >
            <span className="block truncate text-[13px] font-medium text-foreground hover:underline">
              {threat.description || threat.type}
            </span>
            <span className="flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
              <span className="truncate">
                {threat.resourceType} in {names.project(threat.projectId) ?? threat.projectId}
              </span>
              <BlockedBadge state={names.blocked.project(threat.projectId)} compact />
            </span>
          </button>
          <span className="w-20 shrink-0 text-end text-[12px] text-muted-foreground">
            <When date={threat.$createdAt} />
          </span>
        </>
      )}
    />
  )
}
