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
import { adminErrorMessage } from '../../_components/AdminTable'
import { EntityLink, Facts, Panel, StatusBadge, When } from '../../_components/Cells'
import { EntityShell, SectionPane, type EntityAction } from '../../_components/EntityShell'
import { useAdminSearch } from '../../_components/use-admin-search'

type OperatorUser = Models.User & { impersonator?: boolean }

const SECTIONS = [
  { id: 'overview', label: 'Overview', icon: UserRound },
  { id: 'organizations', label: 'Organizations', icon: Building2 },
  { id: 'sessions', label: 'Sessions', icon: KeyRound },
] as const

const HEAD =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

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
            {data.impersonator ? <Badge variant="info">Operator</Badge> : null}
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
          <p className="m-4 rounded-lg border border-red-500/30 bg-red-500/5 px-4 py-3 text-[13px] text-red-600 dark:text-red-400">
            {adminErrorMessage(user.error)}
          </p>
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
            <Button size="sm" variant="outline" className="h-8 text-[13px]" onClick={impersonate}>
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
        description="Admin calls the Admin API; impersonation browses console users and acts as them. The Console cannot read the admin flag, so both buttons are shown for it."
      >
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="text-[13px] text-foreground">Admin</span>
            <div className="flex gap-2">
              <Button size="sm" variant="outline" className="h-8 text-[13px]" onClick={() => openAction('admin', { value: 'true' })}>
                Grant
              </Button>
              <Button size="sm" variant="outline" className="h-8 text-[13px]" onClick={() => openAction('admin', { value: 'false' })}>
                Revoke
              </Button>
            </div>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="text-[13px] text-foreground">
              Impersonation{' '}
              <span className="text-muted-foreground">· {user.impersonator ? 'on' : 'off'}</span>
            </span>
            <Button
              size="sm"
              variant="outline"
              className="h-8 text-[13px]"
              onClick={() => openAction('impersonator', { value: String(!user.impersonator) })}
            >
              {user.impersonator ? 'Revoke' : 'Grant'}
            </Button>
          </div>
        </div>
      </Panel>
    </div>
  )
}

function Memberships({
  query,
}: {
  query: ReturnType<typeof useQuery<Models.MembershipList>>
}) {
  const navigate = useNavigate()
  if (query.isError) {
    return <p className="m-4 text-[13px] text-red-600 dark:text-red-400">{adminErrorMessage(query.error)}</p>
  }
  if (!query.data) return <p className="p-4 text-[13px] text-muted-foreground">Loading</p>
  if (query.data.memberships.length === 0) {
    return <p className="px-6 py-16 text-center text-[14px] font-medium">No organizations</p>
  }
  return (
    <Table>
      <TableHeader>
        <TableRow className="hover:bg-transparent border-b border-border">
          <TableHead className={HEAD}>Organization</TableHead>
          <TableHead className={HEAD}>Roles</TableHead>
          <TableHead className={HEAD}>Status</TableHead>
          <TableHead className={HEAD}>Joined</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {query.data.memberships.map((m) => (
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
  if (sessions.isError) {
    return <p className="m-4 text-[13px] text-red-600 dark:text-red-400">{adminErrorMessage(sessions.error)}</p>
  }
  if (!sessions.data) return <p className="p-4 text-[13px] text-muted-foreground">Loading</p>
  if (sessions.data.sessions.length === 0) {
    return <p className="px-6 py-16 text-center text-[14px] font-medium">No active sessions</p>
  }
  return (
    <Table>
      <TableHeader>
        <TableRow className="hover:bg-transparent border-b border-border">
          <TableHead className={HEAD}>Client</TableHead>
          <TableHead className={HEAD}>Location</TableHead>
          <TableHead className={HEAD}>Sign-in</TableHead>
          <TableHead className={HEAD}>Created</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {sessions.data.sessions.map((s) => (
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
