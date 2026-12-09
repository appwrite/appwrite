import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import type { Models } from '@appwrite.io/console'
import { Info, MoreHorizontal, UsersRound } from 'lucide-react'
import { PhotoAvatar } from '@/components/global/shared/Avatar'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { adminStaffQueryOptions } from '@/lib/react-query/hooks/admin'
import { AdminTable, useAdminPaging, type AdminColumn } from '../_components/AdminTable'
import { StatusBadge, When } from '../_components/Cells'
import { SectionPane } from '../_components/EntityShell'
import { IdFilter } from '../_components/Filters'
import { PaneToolbar } from '../_components/Pane'
import { useAdminSearch } from '../_components/use-admin-search'

/**
 * Staff: console users who can open Admin (the `impersonator` flag), and the
 * place to add more or change what they can do.
 */
export function View() {
  const navigate = useNavigate()
  const { search, setSearch, openAction } = useAdminSearch()
  const term = search.q ?? ''
  const [paging, setPaging] = useAdminPaging(term)
  const query = useQuery(adminStaffQueryOptions(term, paging))

  const columns: AdminColumn<Models.User>[] = [
    {
      key: 'user',
      header: 'Person',
      cell: (u) => (
        <div className="flex min-w-0 items-center gap-3">
          <PhotoAvatar userId={u.$id} name={u.name || u.email} size="md" />
          <div className="min-w-0">
            <p className="truncate text-[13px] font-medium text-foreground">
              {u.name || u.email || u.$id}
            </p>
            <p className="truncate text-[12px] text-muted-foreground">
              {u.name ? u.email : u.$id}
            </p>
          </div>
        </div>
      ),
    },
    {
      key: 'access',
      header: 'Access',
      cell: () => <Badge variant="outline">Impersonation</Badge>,
    },
    {
      key: 'mfa',
      header: 'MFA',
      cell: (u) =>
        u.mfa ? (
          <span className="text-[13px] text-foreground">On</span>
        ) : (
          <span className="text-[13px] text-amber-600 dark:text-amber-400">Off</span>
        ),
    },
    {
      key: 'status',
      header: 'Status',
      cell: (u) => <StatusBadge status={u.status ? 'active' : 'blocked'} />,
    },
    { key: 'active', header: 'Last active', cell: (u) => <When date={u.accessedAt} /> },
    { key: 'joined', header: 'Joined', cell: (u) => <When date={u.registration || u.$createdAt} /> },
  ]

  return (
    <SectionPane
      title="Staff"
      toolbar={
        <PaneToolbar onReload={() => void query.refetch()} isReloading={query.isFetching}>
          <IdFilter
            value={search.q}
            onChange={(q) => setSearch({ q })}
            placeholder="Search staff"
          />
        </PaneToolbar>
      }
    >
      <div className="flex shrink-0 items-start gap-2.5 border-b border-border bg-muted/30 px-4 py-2.5 text-[12px] text-muted-foreground">
        <Info className="mt-px h-3.5 w-3.5 shrink-0" />
        <p>
          Everyone here can open Admin and act as any console user. Admin API
          access is granted per person, but Cloud does not return it yet, so it
          is not listed.
        </p>
      </div>
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="people"
        emptyIcon={UsersRound}
        columns={columns}
        emptyTitle={term ? 'No staff match' : 'No staff yet'}
        emptyDescription={term ? undefined : 'Add a console user to give them access to Admin.'}
        onRowClick={(u) =>
          void navigate({ to: '/admin/users/$userId', params: { userId: u.$id } })
        }
        rowActions={(u) => (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" className="h-8 w-8" aria-label="Staff actions">
                <MoreHorizontal className="h-4 w-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-52">
              <DropdownMenuItem
                onSelect={() =>
                  void navigate({ to: '/admin/users/$userId', params: { userId: u.$id } })
                }
              >
                Open user
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onSelect={() => openAction('admin', { userId: u.$id, value: 'true' })}
              >
                Grant Admin API access
              </DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() => openAction('admin', { userId: u.$id, value: 'false' })}
              >
                Revoke Admin API access
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                variant="destructive"
                onSelect={() =>
                  openAction('impersonator', { userId: u.$id, value: 'false' })
                }
              >
                Remove from staff
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      />
    </SectionPane>
  )
}
