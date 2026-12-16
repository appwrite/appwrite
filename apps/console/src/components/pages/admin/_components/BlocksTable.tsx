import { useMemo, useState, type ReactNode } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { Ban, Boxes, ShieldAlert, ShieldCheck, Trash2 } from 'lucide-react'
import { useNavigate } from '@tanstack/react-router'
import { toast } from 'sonner'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { adminEntityPath } from '@/lib/admin/entities'
import { sdk } from '@/lib/appwrite/sdk'
import {
  adminBlocksQueryOptions,
  useAdminRefresh,
  type AdminBlockFilters,
} from '@/lib/react-query/hooks/admin'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { toastActionError } from '../actions/ActionDialog'
import { AdminEmpty, AdminTable, useAdminPaging, type AdminColumn } from './AdminTable'
import { EntityLink, ExpiryCell, ResourceCell, StatusBadge, When } from './Cells'
import { useAdminSearch } from './use-admin-search'

/** Resource blocks, newest first, each removable. */
export function BlocksTable({
  filters,
  hideProject,
  projects,
}: {
  filters: AdminBlockFilters
  hideProject?: boolean
  /** The projects the blocks are on, when known: names them and finds their pages. */
  projects?: readonly Models.Project[]
}) {
  const projectsById = useMemo(
    () => new Map((projects ?? []).map((project) => [project.$id, project])),
    [projects],
  )
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminBlocksQueryOptions(filters, paging))
  const navigate = useNavigate()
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
        <ResourceCell
          type={b.resourceType}
          secondary={
            b.resourceType === 'projects'
              ? 'Whole project'
              : b.resourceId || `Every ${b.resourceType.endsWith('s') ? b.resourceType.slice(0, -1) : b.resourceType} in the project`
          }
          className="max-w-[260px]"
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
              <EntityLink
                entity={{
                  kind: 'project',
                  id: b.projectId,
                  name: projectsById.get(b.projectId)?.name || undefined,
                  organizationId: projectsById.get(b.projectId)?.teamId,
                }}
                withIcon
              />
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
      cell: (b) => <ExpiryCell date={b.expiredAt} />,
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
        rowMenu={(b) => ({
          noun: 'block',
          tabs: [
            {
              label: 'Project',
              icon: Boxes,
              onSelect: () =>
                void navigate({ href: adminEntityPath({ kind: 'project', id: b.projectId }, { section: 'blocks' }) }),
            },
            ...(b.threatId
              ? [{ label: 'Threat', icon: ShieldAlert, onSelect: () => setSearch({ threatId: b.threatId }, { replace: false }) }]
              : []),
          ],
          copy: {
            id: b.$id,
            values: [
              { label: 'project ID', value: b.projectId },
              { label: 'resource ID', value: b.resourceId },
            ],
            json: () => b,
          },
          last: [{ label: 'Remove', icon: Trash2, onSelect: () => setRemoving(b) }],
        })}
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

/**
 * A block that is not in the blocks list: a user's or an organization's own
 * status. Sits above the project blocks of the same page.
 */
export function BlockNotice({
  title,
  children,
  action,
}: {
  title: string
  children?: ReactNode
  action?: ReactNode
}) {
  return (
    <Alert className="border-red-500/30 bg-red-500/5">
      <Ban className="text-red-600 dark:text-red-400" />
      <AlertTitle className="text-[13px] font-medium text-red-700 dark:text-red-400">
        {title}
      </AlertTitle>
      <AlertDescription className="text-[12px] leading-snug text-muted-foreground">
        {children}
        {action ? <div className="mt-1.5">{action}</div> : null}
      </AlertDescription>
    </Alert>
  )
}

/** Cloud takes up to this many values in one equal query. */
const PROJECT_IDS_MAX = 100

/**
 * Every block that reaches a user or an organization: notices for statuses
 * that block, then the blocks on their projects and the resources in them.
 */
export function ProjectsBlocks({
  notices,
  projects,
  pending,
  scope,
}: {
  notices: ReactNode[]
  /** Projects with a block, from their organizations' project lists. */
  projects: readonly Models.Project[]
  pending: boolean
  /** Whose projects: `this organization's`, `this user's organizations'`. */
  scope: string
}) {
  const ids = projects.map((project) => project.$id).slice(0, PROJECT_IDS_MAX)
  return (
    <>
      {notices.length ? (
        <div className="space-y-2 border-b border-border p-4">{notices}</div>
      ) : null}
      {pending ? (
        <p className="p-4 text-[13px] text-muted-foreground">Looking for blocked projects</p>
      ) : ids.length ? (
        <BlocksTable filters={{ projectId: ids }} projects={projects} />
      ) : (
        <AdminEmpty
          icon={ShieldCheck}
          title="No project is blocked"
          description={`Blocks on ${scope} projects and the resources in them appear here.`}
        />
      )}
    </>
  )
}
