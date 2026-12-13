import { useEffect, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import {
  Activity,
  Boxes,
  DatabaseZap,
  Eye,
  Globe,
  Layers,
  Pencil,
  RefreshCcw,
  ShieldAlert,
  ShieldBan,
  ShieldCheck,
  Undo2,
  UserPlus,
  Users,
  Wallet,
} from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  isBlockedOrganization,
  organizationBlockState,
  projectBlockState,
} from '@/lib/admin/blocks'
import { ORGANIZATION_SECTIONS, recordAdminEntity } from '@/lib/admin/entities'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  adminOrganizationActorsQueryOptions,
  adminOrganizationAggregationsQueryOptions,
  adminOrganizationBlockedProjectsQueryOptions,
  adminOrganizationDomainsQueryOptions,
  adminOrganizationMembershipsQueryOptions,
  adminOrganizationProjectsQueryOptions,
  adminOrganizationQueryOptions,
} from '@/lib/react-query/hooks/admin'
import { getPlanDisplayName } from '@/lib/utils/plan-badge'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'
import { AdminError, AdminTable, useAdminPaging, type AdminColumn } from '../../_components/AdminTable'
import { CreditsTable, InvoicesTable, PaymentsTable } from '../../_components/BillingTables'
import { BlockNotice, ProjectsBlocks } from '../../_components/BlocksTable'
import {
  BlockedBadge,
  EntityLink,
  Facts,
  IdCell,
  Money,
  Panel,
  PlanBadge,
  Stacked,
  StatusBadge,
  When,
  useAdminNames,
} from '../../_components/Cells'
import { useEntityMenu } from '../../_components/EntityMenu'
import { EntityShell, SectionPane, type EntityAction } from '../../_components/EntityShell'
import { SearchFilter } from '../../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../../_components/Pane'
import { ThreatsTable } from '../../_components/ThreatsTable'
import { useAdminSearch } from '../../_components/use-admin-search'

const SECTIONS = ORGANIZATION_SECTIONS

/** An organization: its projects, people, money and risk in one place. */
export function View({ organizationId }: { organizationId: string }) {
  const navigate = useNavigate()
  const { search, openAction } = useAdminSearch()
  const organization = useQuery(adminOrganizationQueryOptions(organizationId))
  const actors = useQuery(adminOrganizationActorsQueryOptions(organizationId))
  const org = organization.data
  const section = SECTIONS.some((s) => s.id === search.section) ? search.section! : 'overview'
  const owner = actors.data?.[0]
  const blocked = !!org && isBlockedOrganization(org.status)
  // Read once here: the header, the Blocks section and its count share it.
  const blockedProjects = useQuery(adminOrganizationBlockedProjectsQueryOptions(organizationId))
  const projectsWithBlocks = blockedProjects.data ?? []
  const projectBlocks = projectsWithBlocks.reduce(
    (count, project) => count + (project.blocks?.length ?? 0),
    0,
  )

  useEffect(() => {
    if (!org) return
    recordAdminEntity({
      kind: 'organization',
      id: org.$id,
      name: org.name || undefined,
      detail: getPlanDisplayName(getPlanNameFromTier(org.billingPlan)),
    })
  }, [org])

  const openAsOwner = owner
    ? () =>
        void navigate({
          to: '/impersonate/$userId',
          params: { userId: owner.userId },
          search: { redirect: `/organizations/${organizationId}` },
        })
    : undefined

  const actions: EntityAction[] = [
    { action: 'plan', label: 'Change plan', icon: Layers },
    { action: 'credit', label: 'Grant credits', icon: Wallet },
    { action: 'refund', label: 'Refund invoice', icon: Undo2 },
    { action: 'aggregate', label: 'Recalculate usage', icon: RefreshCcw },
    { action: 'cache', label: 'Purge cache', icon: DatabaseZap },
    { action: 'member', label: 'Add member', icon: UserPlus },
    ...(openAsOwner ? [{ label: 'Open Console as owner', icon: Eye, onSelect: openAsOwner }] : []),
    blocked
      ? { action: 'unblock' as const, label: 'Unblock organization', icon: ShieldCheck }
      : { action: 'block' as const, label: 'Block organization', icon: ShieldBan, destructive: true },
  ]

  const content = (() => {
    if (organization.isError) {
      return (
        <SectionPane title="Organization">
          <AdminError error={organization.error} />
        </SectionPane>
      )
    }
    switch (section) {
      case 'projects':
        return <Projects organizationId={organizationId} />
      case 'members':
        return <Members organizationId={organizationId} />
      case 'domains':
        return <Domains organizationId={organizationId} />
      case 'usage':
        return <Usage organizationId={organizationId} />
      case 'credits':
        return (
          <BillingSection title="Credits" action="credit" actionLabel="Grant credits">
            <CreditsTable filters={{ teamId: organizationId }} hideOrganization />
          </BillingSection>
        )
      case 'invoices':
        return (
          <BillingSection title="Invoices" action="refund" actionLabel="Refund">
            <InvoicesTable filters={{ teamId: organizationId }} hideOrganization />
          </BillingSection>
        )
      case 'payments':
        return (
          <BillingSection title="Payments">
            <PaymentsTable filters={{ teamId: organizationId }} hideOrganization />
          </BillingSection>
        )
      case 'blocks':
        return (
          <SectionPane title="Blocks">
            <ProjectsBlocks
              scope="this organization's"
              projects={projectsWithBlocks}
              pending={blockedProjects.isPending}
              notices={
                org && blocked
                  ? [
                      <BlockNotice
                        key="organization"
                        title="This organization is blocked"
                        action={
                          <Button
                            size="sm"
                            variant="outline"
                            className={PANE_BUTTON_CLASSNAME}
                            onClick={() => openAction('unblock')}
                          >
                            Unblock organization
                          </Button>
                        }
                      >
                        <p>{organizationBlockState(org)?.detail}</p>
                        {org.remarks ? <p>{org.remarks}</p> : null}
                      </BlockNotice>,
                    ]
                  : []
              }
            />
          </SectionPane>
        )
      case 'threats':
        return (
          <SectionPane title="Threats">
            <ThreatsTable filters={{ teamId: organizationId }} hide={['organization']} />
          </SectionPane>
        )
      default:
        return (
          <SectionPane
            title="Overview"
            actions={
              openAsOwner ? (
                <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME} onClick={openAsOwner}>
                  Open Console as owner
                </Button>
              ) : undefined
            }
          >
            {org ? (
              <Overview organization={org} owner={owner} ownerPending={actors.isPending} />
            ) : (
              <p className="p-4 text-[13px] text-muted-foreground">Loading</p>
            )}
          </SectionPane>
        )
    }
  })()

  return (
    <EntityShell
      entity={{ kind: 'organization', id: organizationId, name: org?.name || undefined }}
      badges={
        org ? (
          <>
            <PlanBadge plan={org.billingPlan} />
            <BlockedBadge state={organizationBlockState(org)} />
            {!blocked && projectsWithBlocks.length ? (
              <BlockedBadge
                state={{
                  level: 'partial',
                  detail: projectsWithBlocks.map((p) => p.name || p.$id).join(', '),
                }}
                label={`Blocks in ${projectsWithBlocks.length} ${projectsWithBlocks.length === 1 ? 'project' : 'projects'}`}
              />
            ) : null}
            {org.markedForDeletion ? <Badge variant="warning">Deleting</Badge> : null}
          </>
        ) : null
      }
      sections={SECTIONS.map((s) => ({
        ...s,
        count:
          s.id === 'projects'
            ? org?.projects.length
            : s.id === 'members'
              ? org?.total
              : s.id === 'blocks' && org && !blockedProjects.isPending
                ? (blocked ? 1 : 0) + projectBlocks
                : undefined,
      }))}
      section={section}
      actions={actions}
    >
      {content}
    </EntityShell>
  )
}

function Overview({
  organization: org,
  owner,
  ownerPending,
}: {
  organization: Models.Organization
  owner: Models.Membership | undefined
  ownerPending: boolean
}) {
  const names = useAdminNames({ users: [owner?.userId] })
  return (
    <div className="space-y-4 p-4">
      <Panel title="Organization">
        <Facts
          facts={[
            { label: 'Name', value: org.name || null },
            {
              label: 'Status',
              value: isBlockedOrganization(org.status) ? (
                <BlockedBadge state={organizationBlockState(org)} />
              ) : (
                <StatusBadge status={org.status} />
              ),
            },
            {
              label: 'Owner',
              loading: ownerPending,
              value: owner ? (
                <EntityLink
                  entity={{
                    kind: 'user',
                    id: owner.userId,
                    name: owner.userName || owner.userEmail || undefined,
                    blocked: names.blocked.user(owner.userId),
                  }}
                />
              ) : null,
            },
            { label: 'Members', value: org.total },
            { label: 'Projects', value: org.projects.length },
            { label: 'Platform', value: org.platform || null },
            { label: 'Created', value: <When date={org.$createdAt} /> },
            { label: 'Remarks', value: org.remarks || null },
            { label: 'SSO required', value: org.ssoRequired ? 'Yes' : 'No' },
            { label: 'Marked for deletion', value: org.markedForDeletion ? 'Yes' : 'No' },
          ]}
        />
      </Panel>
      <Panel title="Billing">
        <Facts
          facts={[
            { label: 'Plan', value: <span className="inline-flex items-center gap-2"><PlanBadge plan={org.billingPlan} /><span className="font-mono text-[12px] text-muted-foreground">{org.billingPlan}</span></span> },
            { label: 'Scheduled downgrade', value: org.billingPlanDowngrade || null },
            { label: 'Billing email', value: org.billingEmail || null },
            { label: 'Payment method', value: org.paymentMethodId ? 'On file' : 'None' },
            { label: 'Backup method', value: org.backupPaymentMethodId ? 'On file' : 'None' },
            { label: 'Budget', value: org.billingBudget != null ? <Money amount={org.billingBudget} /> : null },
            { label: 'Billing started', value: <When date={org.billingStartDate} /> },
            { label: 'Current invoice', value: <When date={org.billingCurrentInvoiceDate} /> },
            { label: 'Next invoice', value: <When date={org.billingNextInvoiceDate} /> },
            { label: 'Trial started', value: org.billingTrialStartDate ? <When date={org.billingTrialStartDate} /> : null },
            { label: 'Education ends', value: org.educationExpiresAt ? <When date={org.educationExpiresAt} /> : null },
            { label: 'BAA', value: org.agreementBAA || null },
            { label: 'Running aggregation', value: org.billingAggregationId ? <IdCell id={org.billingAggregationId} /> : null },
            { label: 'Running invoice', value: org.billingInvoiceId ? <IdCell id={org.billingInvoiceId} /> : null },
          ]}
        />
      </Panel>
    </div>
  )
}

function BillingSection({
  title,
  action,
  actionLabel,
  children,
}: {
  title: string
  action?: 'credit' | 'refund'
  actionLabel?: string
  children: React.ReactNode
}) {
  const { openAction } = useAdminSearch()
  return (
    <SectionPane
      title={title}
      actions={
        action ? (
          <Button size="sm" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction(action)}>
            {actionLabel}
          </Button>
        ) : undefined
      }
    >
      {children}
    </SectionPane>
  )
}

/** Server-side search of a section, kept in the URL as `q`. */
function useSectionSearch() {
  const { search, setSearch } = useAdminSearch()
  const [draft, setDraft] = useState(search.q ?? '')
  const debounced = useDebouncedValue(draft.trim(), 200)
  useEffect(() => {
    if ((search.q ?? '') !== debounced) setSearch({ q: debounced || undefined })
  }, [debounced, search.q, setSearch])
  return { draft, setDraft, term: search.q ?? '' }
}

function Projects({ organizationId }: { organizationId: string }) {
  const navigate = useNavigate()
  const { openAction } = useAdminSearch()
  const entityMenu = useEntityMenu()
  const { draft, setDraft, term } = useSectionSearch()
  const [paging, setPaging] = useAdminPaging(term)
  const query = useQuery(adminOrganizationProjectsQueryOptions(organizationId, term, paging))

  const columns: AdminColumn<Models.Project>[] = [
    {
      key: 'name',
      header: 'Project',
      cell: (p) => (
        <Stacked
          primary={p.name || p.$id}
          secondary={p.parentId ? `${p.$id} · environment of ${p.parentId}` : p.$id}
          className="max-w-[280px]"
        />
      ),
    },
    { key: 'region', header: 'Region', cell: (p) => <span className="font-mono text-[12px] uppercase text-muted-foreground">{p.region || '—'}</span> },
    { key: 'status', header: 'Status', cell: (p) => <ProjectStatus project={p} /> },
    { key: 'accessed', header: 'Console visit', cell: (p) => <When date={p.consoleAccessedAt} /> },
    { key: 'created', header: 'Created', cell: (p) => <When date={p.$createdAt} /> },
  ]

  return (
    <SectionPane
      title="Projects"
      toolbar={
        <PaneToolbar onReload={() => void query.refetch()} isReloading={query.isFetching}>
          <SearchFilter value={draft} onChange={setDraft} placeholder="Search projects" />
        </PaneToolbar>
      }
    >
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="projects"
        emptyIcon={Boxes}
        columns={columns}
        emptyTitle={term ? 'No projects match' : 'No projects'}
        onRowClick={(p) =>
          void navigate({
            to: '/admin/projects/$projectId',
            params: { projectId: p.$id },
            search: { organizationId },
          })
        }
        rowMenu={(p) =>
          entityMenu(
            { kind: 'project', id: p.$id, name: p.name, organizationId },
            {
              actions: [
                { label: 'Record threat', icon: ShieldAlert, onSelect: () => openAction('threat', { projectId: p.$id }) },
                { label: 'Purge cache', icon: DatabaseZap, onSelect: () => openAction('cache', { projectId: p.$id, value: 'project' }) },
                { label: 'Recalculate usage', icon: RefreshCcw, onSelect: () => openAction('aggregate', { projectId: p.$id }) },
              ],
              values: [{ label: 'region', value: p.region }],
              json: () => p,
            },
          )
        }
      />
    </SectionPane>
  )
}

/** A project's status, or its block in place of it when the whole project is blocked. */
function ProjectStatus({ project }: { project: Models.Project }) {
  const block = projectBlockState(project.blocks)
  if (block?.level === 'full') return <BlockedBadge state={block} />
  return (
    <span className="inline-flex items-center gap-1.5">
      <StatusBadge status={project.status || 'active'} />
      <BlockedBadge state={block} />
    </span>
  )
}

function Members({ organizationId }: { organizationId: string }) {
  const navigate = useNavigate()
  const { openAction } = useAdminSearch()
  const entityMenu = useEntityMenu()
  const { draft, setDraft, term } = useSectionSearch()
  const [paging, setPaging] = useAdminPaging(term)
  const query = useQuery(adminOrganizationMembershipsQueryOptions(organizationId, term, paging))
  // Memberships do not say whether the user is blocked: one lookup per page does.
  const names = useAdminNames({ users: query.data?.items.map((m) => m.userId) ?? [] })

  const columns: AdminColumn<Models.Membership>[] = [
    {
      key: 'member',
      header: 'Member',
      cell: (m) => (
        <Stacked
          primary={m.userName || m.userEmail || m.userId}
          secondary={m.userName ? m.userEmail : m.userPhone || m.userId}
          mono={false}
          className="max-w-[280px]"
        />
      ),
    },
    { key: 'roles', header: 'Roles', cell: (m) => <span className="text-[13px] capitalize">{m.roles.join(', ')}</span> },
    { key: 'mfa', header: 'MFA', cell: (m) => (m.mfa ? 'On' : 'Off') },
    {
      key: 'status',
      header: 'Status',
      cell: (m) =>
        names.blocked.user(m.userId) ? (
          <BlockedBadge state={names.blocked.user(m.userId)} />
        ) : (
          <StatusBadge status={m.confirm ? 'active' : 'pending'} />
        ),
    },
    { key: 'active', header: 'Last active', cell: (m) => <When date={m.userAccessedAt} /> },
  ]

  return (
    <SectionPane
      title="Members"
      actions={
        <Button size="sm" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('member')}>
          Add member
        </Button>
      }
      toolbar={
        <PaneToolbar onReload={() => void query.refetch()} isReloading={query.isFetching}>
          <SearchFilter value={draft} onChange={setDraft} placeholder="Search members" />
        </PaneToolbar>
      }
    >
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="members"
        emptyIcon={Users}
        columns={columns}
        emptyTitle={term ? 'No members match' : 'No members'}
        onRowClick={(m) =>
          void navigate({ to: '/admin/users/$userId', params: { userId: m.userId } })
        }
        rowMenu={(m) =>
          entityMenu(
            { kind: 'user', id: m.userId, name: m.userName || undefined },
            {
              actions: [
                {
                  label: 'Update roles',
                  icon: Pencil,
                  onSelect: () =>
                    openAction('roles', {
                      membershipId: m.$id,
                      userId: m.userId,
                      value: m.roles.join(','),
                    }),
                },
              ],
              values: [
                { label: 'email', value: m.userEmail },
                { label: 'membership ID', value: m.$id },
              ],
            },
          )
        }
      />
    </SectionPane>
  )
}

function Domains({ organizationId }: { organizationId: string }) {
  const { draft, setDraft, term } = useSectionSearch()
  const [paging, setPaging] = useAdminPaging(term)
  const query = useQuery(adminOrganizationDomainsQueryOptions(organizationId, term, paging))
  const columns: AdminColumn<Models.Domain>[] = [
    { key: 'domain', header: 'Domain', cell: (d) => <span className="font-medium">{d.domain}</span> },
    { key: 'registrar', header: 'Registrar', cell: (d) => d.registrar || '—' },
    { key: 'renewal', header: 'Auto-renew', cell: (d) => (d.autoRenewal ? 'On' : 'Off') },
    { key: 'price', header: 'Renewal price', cell: (d) => <Money amount={d.renewalPrice} /> },
    { key: 'expire', header: 'Expires', cell: (d) => <When date={d.expire} /> },
  ]
  return (
    <SectionPane
      title="Domains"
      toolbar={
        <PaneToolbar onReload={() => void query.refetch()} isReloading={query.isFetching}>
          <SearchFilter value={draft} onChange={setDraft} placeholder="Search domains" />
        </PaneToolbar>
      }
    >
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="domains"
        emptyIcon={Globe}
        columns={columns}
        emptyTitle={term ? 'No domains match' : 'No domains'}
        rowMenu={(d) => ({
          noun: 'domain',
          copy: { id: d.$id, values: [{ label: 'domain', value: d.domain }], json: () => d },
        })}
      />
    </SectionPane>
  )
}

function Usage({ organizationId }: { organizationId: string }) {
  const { openAction } = useAdminSearch()
  const [paging, setPaging] = useAdminPaging(organizationId)
  const query = useQuery(adminOrganizationAggregationsQueryOptions(organizationId, paging))
  const columns: AdminColumn<Models.AggregationTeam>[] = [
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
    { key: 'executions', header: 'Executions', cell: (a) => a.usageExecutions.toLocaleString() },
    { key: 'bandwidth', header: 'Bandwidth', cell: (a) => formatBytes(a.usageBandwidth) },
    { key: 'storage', header: 'Storage', cell: (a) => formatBytes(a.usageStorage) },
    { key: 'users', header: 'Users', cell: (a) => a.usageUsers.toLocaleString() },
  ]
  return (
    <SectionPane
      title="Usage"
      actions={
        <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('aggregate')}>
          Recalculate
        </Button>
      }
    >
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="periods"
        emptyIcon={Activity}
        columns={columns}
        emptyTitle="No usage recorded"
        emptyDescription="Usage appears once an aggregation has run."
      />
    </SectionPane>
  )
}

function formatBytes(bytes: number) {
  if (!bytes) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1000)), units.length - 1)
  return `${(bytes / 1000 ** index).toFixed(index === 0 ? 0 : 1)} ${units[index]}`
}
