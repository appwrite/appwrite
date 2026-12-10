import { useEffect } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import {
  Bell,
  Building2,
  DatabaseZap,
  Eye,
  KeyRound,
  Pencil,
  ShieldBan,
  ShieldCheck,
  UserPlus,
} from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { USER_SECTIONS, recordAdminEntity } from '@/lib/admin/entities'
import {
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
  SkeletonRows,
  useAdminPaging,
  type AdminColumn,
} from '../../_components/AdminTable'
import { cn } from '@/lib/utils'
import { EntityLink, Facts, Panel, StatusBadge, When } from '../../_components/Cells'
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
            {blocked ? <Badge variant="error">Blocked</Badge> : null}
            {data.impersonator ? <Badge variant="outline">Staff</Badge> : null}
          </>
        ) : null
      }
      sections={SECTIONS.map((s) => ({
        ...s,
        count: s.id === 'organizations' ? organizations.data?.total : undefined,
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
      ) : section === 'sessions' ? (
        <SectionPane title="Sessions">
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
  const { openAction } = useAdminSearch()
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
        description="What this person can do in Admin. Cloud does not return the Admin API flag, so both of its actions are offered."
      >
        <div className="divide-y divide-border">
          <StaffRow
            label="Impersonation"
            description="Opens Admin, browses console users and acts as any of them."
            state={user.impersonator ? 'On' : 'Off'}
          >
            <Button
              size="sm"
              variant="outline"
              className={PANE_BUTTON_CLASSNAME}
              onClick={() => openAction('impersonator', { value: String(!user.impersonator) })}
            >
              {user.impersonator ? 'Revoke' : 'Grant'}
            </Button>
          </StaffRow>
          <StaffRow
            label="Admin API"
            description="Organizations, billing, threats, blocks and caches."
          >
            <Button
              size="sm"
              variant="outline"
              className={PANE_BUTTON_CLASSNAME}
              onClick={() => openAction('admin', { value: 'true' })}
            >
              Grant
            </Button>
            <Button
              size="sm"
              variant="outline"
              className={PANE_BUTTON_CLASSNAME}
              onClick={() => openAction('admin', { value: 'false' })}
            >
              Revoke
            </Button>
          </StaffRow>
        </div>
      </Panel>
    </div>
  )
}

function StaffRow({
  label,
  description,
  state,
  children,
}: {
  label: string
  description: string
  state?: string
  children: React.ReactNode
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
      <div className="flex shrink-0 gap-2">{children}</div>
    </div>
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
      cell: (o) => <EntityLink entity={{ kind: 'organization', id: o.$id, name: o.name || undefined }} />,
    },
    {
      key: 'roles',
      header: 'Roles',
      cell: (o) => <span className="capitalize">{o.roles.join(', ') || '—'}</span>,
    },
    { key: 'members', header: 'Members', cell: (o) => <span className="tabular-nums">{o.members}</span> },
    { key: 'status', header: 'Status', cell: (o) => <StatusBadge status={o.confirm ? 'active' : 'pending'} /> },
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
        {!sessions.data ? <SkeletonRows columns={5} /> : null}
        {sessions.data?.sessions.map((s) => {
          const menu: AdminMenu = {
            noun: 'session',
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
