import { useEffect } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import {
  Building2,
  DatabaseZap,
  Eye,
  KeyRound,
  ShieldBan,
  ShieldCheck,
  UserRound,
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
import { recordAdminEntity } from '@/lib/admin/entities'
import {
  adminUserMembershipsQueryOptions,
  adminUserQueryOptions,
  adminUserSessionsQueryOptions,
} from '@/lib/react-query/hooks/admin'
import { AdminEmpty, AdminError, HEAD_CLASSNAME, SkeletonRows } from '../../_components/AdminTable'
import { EntityLink, Facts, Panel, StatusBadge, When } from '../../_components/Cells'
import { EntityShell, SectionPane, type EntityAction } from '../../_components/EntityShell'
import { PANE_BUTTON_CLASSNAME } from '../../_components/Pane'
import { useAdminSearch } from '../../_components/use-admin-search'

type OperatorUser = Models.User & { impersonator?: boolean }

const SECTIONS = [
  { id: 'overview', label: 'Overview', icon: UserRound, group: 'User' },
  { id: 'organizations', label: 'Organizations', icon: Building2, group: 'User' },
  { id: 'sessions', label: 'Sessions', icon: KeyRound, group: 'Security' },
] as const


/** A console user: profile, organizations, sessions, staff flags and blocks. */
export function View({ userId }: { userId: string }) {
  const navigate = useNavigate()
  const { search } = useAdminSearch()
  const user = useQuery(adminUserQueryOptions(userId))
  const memberships = useQuery(adminUserMembershipsQueryOptions(userId))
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
        count: s.id === 'organizations' ? memberships.data?.total : undefined,
      }))}
      section={section}
      actions={actions}
    >
      {user.isError ? (
        <SectionPane title="User">
          <AdminError error={user.error} />
        </SectionPane>
      ) : section === 'organizations' ? (
        <SectionPane title="Organizations">
          <Memberships query={memberships} />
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

function Memberships({
  query,
}: {
  query: ReturnType<typeof useQuery<Models.MembershipList>>
}) {
  const navigate = useNavigate()
  if (query.isError) return <AdminError error={query.error} />
  if (query.data?.memberships.length === 0) {
    return (
      <AdminEmpty
        icon={Building2}
        title="No organizations"
        description="This user is not a member of any organization."
      />
    )
  }
  return (
    <Table>
      <TableHeader>
        <TableRow className="border-0 hover:bg-transparent">
          <TableHead className={HEAD_CLASSNAME}>Organization</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Roles</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Status</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Joined</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {!query.data ? <SkeletonRows columns={4} /> : null}
        {query.data?.memberships.map((m) => (
          <TableRow
            key={m.$id}
            className="cursor-pointer"
            onClick={() =>
              void navigate({
                to: '/admin/organizations/$organizationId',
                params: { organizationId: m.teamId },
              })
            }
          >
            <TableCell className="px-4 py-3">
              <EntityLink entity={{ kind: 'organization', id: m.teamId, name: m.teamName || undefined }} />
            </TableCell>
            <TableCell className="px-4 py-3 text-[13px] capitalize">{m.roles.join(', ') || '—'}</TableCell>
            <TableCell className="px-4 py-3">
              <StatusBadge status={m.confirm ? 'active' : 'pending'} />
            </TableCell>
            <TableCell className="px-4 py-3">
              <When date={m.joined || m.invited} />
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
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
    <Table>
      <TableHeader>
        <TableRow className="border-0 hover:bg-transparent">
          <TableHead className={HEAD_CLASSNAME}>Client</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Location</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Sign-in</TableHead>
          <TableHead className={HEAD_CLASSNAME}>Created</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {!sessions.data ? <SkeletonRows columns={4} /> : null}
        {sessions.data?.sessions.map((s) => (
          <TableRow key={s.$id}>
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
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
