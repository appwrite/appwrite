import { useEffect } from 'react'
import { useQueries, useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import {
  Bell,
  Building2,
  DatabaseZap,
  Eye,
  KeyRound,
  LogOut,
  MailCheck,
  MailX,
  Pencil,
  Shield,
  ShieldBan,
  ShieldCheck,
  ShieldOff,
  UserCog,
  UserPlus,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import {
  isBlockedOrganization,
  organizationBlockState,
  userBlockState,
} from '@/lib/admin/blocks'
import { USER_SECTIONS, recordAdminEntity } from '@/lib/admin/entities'
import { ruleLinkSearch, signUpRulePreset } from '@/lib/admin/firewall-rule'
import {
  adminOrganizationBlockedProjectsQueryOptions,
  adminUserOrganizationsQueryOptions,
  adminUserQueryOptions,
  adminUserSessionsQueryOptions,
  type AdminUserOrganization,
} from '@/lib/react-query/hooks/admin'
import {
  AdminEmpty,
  AdminError,
  AdminTable,
  HEAD_CLASSNAME,
  useAdminPaging,
  type AdminColumn,
} from '../../_components/AdminTable'
import { cn } from '@/lib/utils'
import { Badge } from '@/components/ui/badge'
import { BlockNotice, ProjectsBlocks } from '../../_components/BlocksTable'
import {
  BlockedBadge,
  EntityLink,
  Facts,
  Panel,
  PlanBadge,
  StatusBadge,
  When,
} from '../../_components/Cells'
import { useEntityMenu } from '../../_components/EntityMenu'
import { EntityShell, SectionPane, type EntityAction } from '../../_components/EntityShell'
import { AdminContextMenu, AdminRowMenu, type AdminMenu } from '../../_components/RowMenu'
import { PANE_BUTTON_CLASSNAME } from '../../_components/Pane'
import { useAdminSearch } from '../../_components/use-admin-search'

type OperatorUser = Models.User & { impersonator?: boolean }

const SECTIONS = USER_SECTIONS


/** A console user: profile, organizations, sessions, staff flags and blocks. */
export function View({ userId }: { userId: string }) {
  const navigate = useNavigate()
  const { search } = useAdminSearch()
  const user = useQuery(adminUserQueryOptions(userId))
  const organizations = useQuery(adminUserOrganizationsQueryOptions(userId))
  const data = user.data as OperatorUser | undefined
  const section = SECTIONS.some((s) => s.id === search.section) ? search.section! : 'overview'
  const blocked = data?.status === false

  // Blocks that reach the user through their organizations: each one's
  // projects carry their blocks, read once per organization and shared with
  // the organization's own page.
  const memberships = organizations.data?.items ?? []
  const blockedOrganizations = memberships.filter((o) => isBlockedOrganization(o.status))
  const blockedProjects = useQueries({
    queries: memberships.map((o) => adminOrganizationBlockedProjectsQueryOptions(o.$id)),
    combine: (results) => ({
      projects: results.flatMap((result) => result.data ?? []),
      pending: results.some((result) => result.isPending),
    }),
  })
  const projectBlocks = blockedProjects.projects.reduce(
    (count, project) => count + (project.blocks?.length ?? 0),
    0,
  )

  useEffect(() => {
    if (!data) return
    recordAdminEntity({
      kind: 'user',
      id: data.$id,
      name: data.name || data.email || data.phone || undefined,
      detail: data.name ? data.email || data.phone : undefined,
    })
  }, [data])

  const impersonate = () =>
    void navigate({ to: '/impersonate/$userId', params: { userId } })

  const actions: EntityAction[] = [
    { label: 'Open Console as user', icon: Eye, onSelect: impersonate },
    { action: 'notification', label: 'Send notification', icon: Bell },
    { action: 'member', label: 'Add to organization', icon: UserPlus },
    { action: 'cache', label: 'Purge cache', icon: DatabaseZap },
    {
      label: 'Account security',
      icon: KeyRound,
      destructive: true,
      items: [
        { action: 'password', label: 'Delete password', icon: KeyRound },
        { action: 'sessions', label: 'Sign out everywhere', icon: LogOut },
        ...(data?.mfa ? [{ action: 'mfa' as const, label: 'Turn off MFA', icon: ShieldOff }] : []),
        data?.emailVerification
          ? { action: 'verification', label: 'Mark email not verified', icon: MailX, fields: { value: 'false' } }
          : { action: 'verification', label: 'Mark email verified', icon: MailCheck, fields: { value: 'true' } },
      ],
    },
    {
      label: 'Staff access',
      icon: UserCog,
      destructive: true,
      items: [
        data?.impersonator
          ? { action: 'impersonator', label: 'Revoke impersonation', icon: ShieldBan, fields: { value: 'false' } }
          : { action: 'impersonator', label: 'Grant impersonation', icon: ShieldCheck, fields: { value: 'true' } },
        { action: 'admin', label: 'Grant Admin API', icon: ShieldCheck, fields: { value: 'true' } },
        { action: 'admin', label: 'Revoke Admin API', icon: ShieldBan, fields: { value: 'false' } },
      ],
    },
    blocked
      ? { action: 'unblock', label: 'Unblock user', icon: ShieldCheck }
      : { action: 'block', label: 'Block user', icon: ShieldBan, destructive: true },
  ]

  return (
    <EntityShell
      entity={{
        kind: 'user',
        id: userId,
        name: data?.name || data?.email || undefined,
      }}
      badges={
        data ? (
          <>
            {/* The user's own block, else the gravest one around them: the
                Blocks section lists them all. */}
            <BlockedBadge state={userBlockState(data)} />
            {blocked ? null : blockedOrganizations.length ? (
              <BlockedBadge
                state={{ level: 'full', detail: blockedOrganizations.map((o) => o.name).join(', ') }}
                label={
                  blockedOrganizations.length === 1
                    ? 'Organization blocked'
                    : `${blockedOrganizations.length} organizations blocked`
                }
              />
            ) : blockedProjects.projects.length ? (
              <BlockedBadge
                state={{
                  level: 'partial',
                  detail: blockedProjects.projects.map((p) => p.name || p.$id).join(', '),
                }}
                label={`Blocks in ${blockedProjects.projects.length} ${blockedProjects.projects.length === 1 ? 'project' : 'projects'}`}
              />
            ) : null}
            {data.impersonator ? <Badge variant="outline">Staff</Badge> : null}
          </>
        ) : null
      }
      sections={SECTIONS.map((s) => ({
        ...s,
        count:
          s.id === 'organizations'
            ? organizations.data?.total
            : s.id === 'blocks' && data && !blockedProjects.pending
              ? (blocked ? 1 : 0) + blockedOrganizations.length + projectBlocks
              : undefined,
      }))}
      section={section}
      actions={actions}
    >
      {user.isError ? (
        <SectionPane title="User">
          <AdminError error={user.error} />
        </SectionPane>
      ) : section === 'organizations' ? (
        <SectionPane title="Organizations" actions={<AddToOrganization />}>
          <Organizations userId={userId} />
        </SectionPane>
      ) : section === 'blocks' ? (
        <SectionPane title="Blocks">
          <ProjectsBlocks
            scope="this user's organizations'"
            projects={blockedProjects.projects}
            pending={organizations.isPending || blockedProjects.pending}
            notices={[
              ...(blocked
                ? [
                    <BlockNotice
                      key="user"
                      title="This user is blocked"
                      action={<UnblockButton label="Unblock user" />}
                    >
                      <p>Every Console request they make is refused, and they cannot sign in.</p>
                    </BlockNotice>,
                  ]
                : []),
              ...blockedOrganizations.map((o) => (
                <BlockNotice key={o.$id} title={`${o.name || o.$id} is blocked`}>
                  <p>{organizationBlockState(o)?.detail}</p>
                  <EntityLink entity={{ kind: 'organization', id: o.$id, name: o.name || undefined }} />
                </BlockNotice>
              )),
            ]}
          />
        </SectionPane>
      ) : section === 'sessions' ? (
        <SectionPane title="Sessions" actions={<SignOutEverywhere userId={userId} />}>
          <Sessions userId={userId} />
        </SectionPane>
      ) : (
        <SectionPane
          title="Overview"
          actions={
            <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME} onClick={impersonate}>
              Open Console as user
            </Button>
          }
        >
          {data ? <Overview user={data} /> : <p className="p-4 text-[13px] text-muted-foreground">Loading</p>}
        </SectionPane>
      )}
    </EntityShell>
  )
}

function Overview({ user }: { user: OperatorUser }) {
  const flags = [
    user.emailIsDisposable ? 'Disposable email' : null,
    user.emailIsFree ? 'Free email' : null,
    user.emailIsCorporate ? 'Corporate email' : null,
    user.passwordPwned ? 'Pwned password' : null,
  ].filter(Boolean)
  return (
    <div className="space-y-4 p-4">
      <Panel title="Profile">
        <Facts
          facts={[
            { label: 'Name', value: user.name || null },
            {
              label: 'Email',
              value: user.email ? (
                <span>
                  {user.email}{' '}
                  <span className="text-muted-foreground">
                    {user.emailVerification ? '· verified' : '· not verified'}
                  </span>
                </span>
              ) : null,
            },
            { label: 'Phone', value: user.phone || null },
            { label: 'Status', value: <StatusBadge status={user.status ? 'active' : 'blocked'} /> },
            { label: 'MFA', value: user.mfa ? 'On' : 'Off' },
            { label: 'Labels', value: user.labels.length ? user.labels.join(', ') : null },
            { label: 'Email signals', value: flags.length ? flags.join(', ') : null },
            { label: 'Registered', value: <When date={user.registration || user.$createdAt} /> },
            { label: 'Last active', value: <When date={user.accessedAt} /> },
            { label: 'Password changed', value: <When date={user.passwordUpdate} /> },
          ]}
        />
      </Panel>
      <Panel
        title="Staff access"
        description="What this person can do in Admin. Change it from Actions, under Staff access."
      >
        <div className="divide-y divide-border">
          <StaffRow
            label="Impersonation"
            description="Opens Admin, browses console users and acts as any of them."
            state={user.impersonator ? 'On' : 'Off'}
          />
          <StaffRow
            label="Admin API"
            description="Organizations, billing, threats, blocks and caches."
            state="Not returned by Cloud"
          />
        </div>
      </Panel>
    </div>
  )
}

function StaffRow({
  label,
  description,
  state,
}: {
  label: string
  description: string
  state?: string
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 py-3 first:pt-0 last:pb-0">
      <div className="min-w-0">
        <p className="text-[13px] font-medium text-foreground">
          {label}
          {state ? (
            <span className="ms-2 font-normal text-muted-foreground">{state}</span>
          ) : null}
        </p>
        <p className="text-[12px] text-muted-foreground">{description}</p>
      </div>
    </div>
  )
}

function UnblockButton({ label }: { label: string }) {
  const { openAction } = useAdminSearch()
  return (
    <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('unblock')}>
      {label}
    </Button>
  )
}

/** Shown while the user has a session to end. */
function SignOutEverywhere({ userId }: { userId: string }) {
  const { openAction } = useAdminSearch()
  const sessions = useQuery(adminUserSessionsQueryOptions(userId))
  if (!sessions.data?.sessions.length) return null
  return (
    <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('sessions')}>
      Sign out everywhere
    </Button>
  )
}

function AddToOrganization() {
  const { openAction } = useAdminSearch()
  return (
    <Button size="sm" className={PANE_BUTTON_CLASSNAME} onClick={() => openAction('member')}>
      Add to organization
    </Button>
  )
}

/** The user's organizations and roles, read as the user. */
function Organizations({ userId }: { userId: string }) {
  const navigate = useNavigate()
  const entityMenu = useEntityMenu()
  const [paging, setPaging] = useAdminPaging(userId)
  const query = useQuery(adminUserOrganizationsQueryOptions(userId, paging))
  const open = (organizationId: string) =>
    void navigate({
      to: '/admin/organizations/$organizationId',
      params: { organizationId },
    })
  // Roles change on the organization's page, where its members are listed.
  const updateRoles = (o: AdminUserOrganization) =>
    void navigate({
      to: '/admin/organizations/$organizationId',
      params: { organizationId: o.$id },
      search: {
        section: 'members',
        action: 'roles',
        membershipId: o.membershipId,
        userId,
        value: o.roles.join(','),
      },
    })

  const columns: AdminColumn<AdminUserOrganization>[] = [
    {
      key: 'organization',
      header: 'Organization',
      cell: (o) => (
        <EntityLink
          entity={{
            kind: 'organization',
            id: o.$id,
            name: o.name || undefined,
            blocked: organizationBlockState(o),
          }}
        />
      ),
    },
    { key: 'plan', header: 'Plan', cell: (o) => (o.plan ? <PlanBadge plan={o.plan} /> : <span className="text-muted-foreground">—</span>) },
    {
      key: 'roles',
      header: 'Roles',
      cell: (o) => <span className="capitalize">{o.roles.join(', ') || '—'}</span>,
    },
    { key: 'members', header: 'Members', cell: (o) => <span className="tabular-nums">{o.members}</span> },
    {
      key: 'status',
      header: 'Status',
      cell: (o) =>
        organizationBlockState(o) ? (
          <BlockedBadge state={organizationBlockState(o)} />
        ) : (
          <StatusBadge status={o.confirm ? 'active' : 'pending'} />
        ),
    },
    { key: 'joined', header: 'Joined', cell: (o) => <When date={o.joined} /> },
  ]

  return (
    <AdminTable
      query={query}
      paging={paging}
      onPagingChange={setPaging}
      columns={columns}
      itemLabel="organizations"
      emptyIcon={Building2}
      emptyTitle="No organizations"
      emptyDescription="This user is not a member of any organization."
      onRowClick={(o) => open(o.$id)}
      rowMenu={(o) =>
        entityMenu(
          { kind: 'organization', id: o.$id, name: o.name || undefined },
          o.membershipId
            ? { actions: [{ label: 'Update roles', icon: Pencil, onSelect: () => updateRoles(o) }] }
            : undefined,
        )
      }
    />
  )
}

function Sessions({ userId }: { userId: string }) {
  const { openAction } = useAdminSearch()
  const sessions = useQuery(adminUserSessionsQueryOptions(userId))
  if (sessions.isError) return <AdminError error={sessions.error} />
  if (sessions.data?.sessions.length === 0) {
    return (
      <AdminEmpty
        icon={KeyRound}
        title="No active sessions"
        description="The user is signed out of the Console everywhere."
      />
    )
  }
  return (
    <Table withScrollContainer={false}>
      <TableHeader>
        <TableRow className="border-0 hover:bg-transparent">
          <TableHead className={HEAD_CLASSNAME}>Client</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Location</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Sign-in</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Created</TableHead>
          <TableHead className={cn(HEAD_CLASSNAME, 'w-[64px]')} />
        </TableRow>
      </TableHeader>
      <TableBody>
        {sessions.data?.sessions.map((s) => {
          const menu: AdminMenu = {
            noun: 'session',
            actions: s.ip
              ? [
                  {
                    label: 'Create firewall rule',
                    icon: Shield,
                    onSelect: () => openAction('rule', ruleLinkSearch(signUpRulePreset(s.ip))),
                  },
                ]
              : undefined,
            copy: {
              id: s.$id,
              values: [{ label: 'IP address', value: s.ip }],
              json: () => s,
            },
          }
          return (
          <AdminContextMenu key={s.$id} menu={menu}>
          <TableRow>
            <TableCell className="px-4 py-3 text-[13px]">
              {[s.clientName, s.osName].filter(Boolean).join(' on ') || '—'}
            </TableCell>
            <TableCell className="px-4 py-3 text-[13px]">
              {s.countryName || '—'}
              <span className="ms-2 font-mono text-[12px] text-muted-foreground">{s.ip}</span>
            </TableCell>
            <TableCell className="px-4 py-3 text-[13px] capitalize">{s.provider || '—'}</TableCell>
            <TableCell className="px-4 py-3">
              <When date={s.$createdAt} />
            </TableCell>
            <TableCell className="px-4 py-3 text-end">
              <AdminRowMenu menu={menu} />
            </TableCell>
          </TableRow>
          </AdminContextMenu>
          )
        })}
      </TableBody>
    </Table>
  )
}
