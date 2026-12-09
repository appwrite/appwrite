import { useState } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { MoreHorizontal, ShieldCheck } from 'lucide-react'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { sdk } from '@/lib/appwrite/sdk'
import {
  adminBlocksQueryOptions,
  useAdminRefresh,
  type AdminBlockFilters,
} from '@/lib/react-query/hooks/admin'
import { toastActionError } from '../actions/ActionDialog'
import { AdminTable, useAdminPaging, type AdminColumn } from './AdminTable'
import { EntityLink, Stacked, StatusBadge, When } from './Cells'
import { useAdminSearch } from './use-admin-search'

/** Resource blocks, newest first, each removable. */
export function BlocksTable({
  filters,
  hideProject,
}: {
  filters: AdminBlockFilters
  hideProject?: boolean
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminBlocksQueryOptions(filters, paging))
  const { setSearch } = useAdminSearch()
  const refresh = useAdminRefresh()
  const [removing, setRemoving] = useState<Models.AdminBlock | null>(null)
  const remove = useMutation({
    mutationFn: (blockId: string) => sdk.forAdmin().deleteBlock({ blockId }),
    onSuccess: async () => {
      toast.success('Block removed')
      await refresh()
      setRemoving(null)
    },
    onError: toastActionError,
  })

  const columns: AdminColumn<Models.AdminBlock>[] = [
    {
      key: 'resource',
      header: 'Blocked',
      cell: (b) => (
        <Stacked
          primary={<span className="capitalize">{b.resourceType}</span>}
          secondary={
            b.resourceType === 'projects'
              ? 'Whole project'
              : b.resourceId || `Every ${b.resourceType.endsWith('s') ? b.resourceType.slice(0, -1) : b.resourceType} in the project`
          }
          className="max-w-[220px]"
        />
      ),
    },
    ...(hideProject
      ? []
      : [
          {
            key: 'project',
            header: 'Project',
            cell: (b: Models.AdminBlock) => (
              <EntityLink entity={{ kind: 'project', id: b.projectId }} />
            ),
          },
        ]),
    { key: 'mode', header: 'Mode', cell: (b) => <StatusBadge status={b.mode} /> },
    {
      key: 'reason',
      header: 'Reason',
      cell: (b) => (
        <p className="max-w-[280px] truncate text-[13px] text-foreground/90" title={b.reason}>
          {b.reason || <span className="text-muted-foreground">—</span>}
        </p>
      ),
    },
    {
      key: 'expires',
      header: 'Expires',
      cell: (b) => (b.expiredAt ? <When date={b.expiredAt} /> : <span className="text-muted-foreground">Never</span>),
    },
    { key: 'created', header: 'Created', cell: (b) => <When date={b.$createdAt} /> },
  ]

  return (
    <>
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="blocks"
        emptyIcon={ShieldCheck}
        columns={columns}
        emptyTitle="Nothing is blocked"
        emptyDescription="Blocks you create appear here."
        rowActions={(b) => (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" className="h-8 w-8" aria-label="Block actions">
                <MoreHorizontal className="h-4 w-4" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-48">
              {b.threatId ? (
                <DropdownMenuItem
                  onSelect={() => setSearch({ threatId: b.threatId }, { replace: false })}
                >
                  View threat
                </DropdownMenuItem>
              ) : null}
              <DropdownMenuItem variant="destructive" onSelect={() => setRemoving(b)}>
                Remove block
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      />
      <ConfirmActionDialog
        open={!!removing}
        onOpenChange={(open) => !open && setRemoving(null)}
        title="Remove block"
        description="Requests to the resource are served again right away."
        confirmLabel="Remove block"
        isConfirming={remove.isPending}
        onConfirm={() => removing && remove.mutate(removing.$id)}
      />
    </>
  )
}
