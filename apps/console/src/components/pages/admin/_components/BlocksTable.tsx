import { useState } from 'react'
import { useInfiniteQuery, useMutation } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { Button } from '@/components/ui/button'
import { sdk } from '@/lib/appwrite/sdk'
import {
  adminBlocksQueryOptions,
  useAdminRefresh,
  type AdminBlockFilters,
} from '@/lib/react-query/hooks/admin'
import { toastActionError } from '../actions/ActionDialog'
import { AdminTable, type AdminColumn } from './AdminTable'
import { EntityLink, StatusBadge, When } from './Cells'
import { useAdminSearch } from './use-admin-search'

/** Resource blocks, newest first, each removable. */
export function BlocksTable({
  filters,
  hideProject,
}: {
  filters: AdminBlockFilters
  hideProject?: boolean
}) {
  const query = useInfiniteQuery(adminBlocksQueryOptions(filters))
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
        <div className="min-w-0">
          <p className="text-[13px] font-medium capitalize text-foreground">
            {b.resourceType}
          </p>
          <p className="truncate font-mono text-[12px] text-muted-foreground">
            {b.resourceType === 'projects' ? 'Whole project' : b.resourceId || 'Every resource of this type'}
          </p>
        </div>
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
        <p className="max-w-[260px] truncate text-[13px] text-muted-foreground" title={b.reason}>
          {b.reason || '—'}
        </p>
      ),
    },
    {
      key: 'threat',
      header: 'Threat',
      cell: (b) =>
        b.threatId ? (
          <button
            type="button"
            className="link-neutral cursor-pointer font-mono text-[12px] hover:underline"
            onClick={(event) => {
              event.stopPropagation()
              setSearch({ threatId: b.threatId }, { replace: false })
            }}
          >
            {b.threatId}
          </button>
        ) : (
          <span className="text-muted-foreground">—</span>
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
        columns={columns}
        emptyTitle="Nothing is blocked"
        emptyDescription="Blocks you create appear here."
        rowActions={(b) => (
          <Button
            size="sm"
            variant="outline"
            className="h-8 text-[13px]"
            onClick={() => setRemoving(b)}
          >
            Remove
          </Button>
        )}
      />
      <ConfirmActionDialog
        open={!!removing}
        onOpenChange={(open) => !open && setRemoving(null)}
        title="Remove block"
        description="Requests to the resource are served again right away."
        confirmLabel="Remove"
        isConfirming={remove.isPending}
        onConfirm={() => removing && remove.mutate(removing.$id)}
      />
    </>
  )
}
