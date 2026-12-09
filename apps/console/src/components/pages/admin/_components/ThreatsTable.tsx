import { useState } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { BlockResourceType, ThreatStatus, type Models } from '@appwrite.io/console'
import { MoreHorizontal, ShieldCheck } from 'lucide-react'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { sdk } from '@/lib/appwrite/sdk'
import type { AdminActionSearch } from '@/lib/admin/search'
import {
  adminThreatQueryOptions,
  adminThreatsQueryOptions,
  useAdminRefresh,
  type AdminThreatFilters,
} from '@/lib/react-query/hooks/admin'
import { toastActionError } from '../actions/ActionDialog'
import { AdminTable, useAdminPaging, type AdminColumn } from './AdminTable'
import { EntityLink, Facts, IdCell, Stacked, StatusBadge, useAdminNames, When } from './Cells'
import { useAdminSearch } from './use-admin-search'

const BLOCKABLE = new Set<string>(Object.values(BlockResourceType))

function singular(type: string) {
  return type.endsWith('s') ? type.slice(0, -1) : type
}

function capitalize(value: string) {
  return value.charAt(0).toUpperCase() + value.slice(1)
}

/** Fields that open the block action for a threat's resource. */
export function threatBlockFields(threat: Models.Threat): AdminActionSearch {
  const type = BLOCKABLE.has(threat.resourceType) ? threat.resourceType : 'projects'
  return {
    projectId: threat.projectId,
    resourceType: type,
    resourceId: type === 'projects' ? undefined : threat.resourceId,
    reason: threat.description || undefined,
  }
}

function useThreatStatus() {
  const refresh = useAdminRefresh()
  return useMutation({
    mutationFn: (args: { threatId: string; status: ThreatStatus }) =>
      sdk.forAdmin().updateThreatStatus(args),
    onSuccess: async (_, args) => {
      toast.success(`Threat ${args.status}`)
      await refresh()
    },
    onError: toastActionError,
  })
}

/**
 * Threats with their actions: resolve, dismiss, reopen, block the resource,
 * delete. Rows open the threat's details beside the list (`?threatId=`).
 */
export function ThreatsTable({
  filters,
  hide = [],
}: {
  filters: AdminThreatFilters
  /** Columns the page already shows, such as the project on a project page. */
  hide?: ('project' | 'organization')[]
}) {
  const [paging, setPaging] = useAdminPaging(filters)
  const query = useQuery(adminThreatsQueryOptions(filters, paging))
  const rows = query.data?.items ?? []
  const names = useAdminNames({
    organizations: hide.includes('organization') ? [] : rows.map((t) => t.teamId),
    projects: hide.includes('project')
      ? []
      : rows.map((t) => ({ organizationId: t.teamId, projectId: t.projectId })),
  })
  const { search, setSearch } = useAdminSearch()
  const status = useThreatStatus()
  const [deleting, setDeleting] = useState<Models.Threat | null>(null)

  const columns: AdminColumn<Models.Threat>[] = [
    {
      key: 'resource',
      header: 'Resource',
      cell: (t) => (
        <Stacked
          primary={<span className="capitalize">{t.resourceType}</span>}
          secondary={t.resourceId}
          className="max-w-[200px]"
        />
      ),
    },
    ...(hide.includes('project')
      ? []
      : [
          {
            key: 'project',
            header: 'Project',
            cell: (t: Models.Threat) => (
              <EntityLink
                entity={{
                  kind: 'project',
                  id: t.projectId,
                  name: names.project(t.projectId),
                  organizationId: t.teamId || undefined,
                }}
              />
            ),
          },
        ]),
    ...(hide.includes('organization')
      ? []
      : [
          {
            key: 'organization',
            header: 'Organization',
            cell: (t: Models.Threat) => (
              <EntityLink
                entity={{ kind: 'organization', id: t.teamId, name: names.organization(t.teamId) }}
              />
            ),
          },
        ]),
    {
      key: 'finding',
      header: 'Finding',
      cell: (t) => (
        <Stacked
          primary={<span className="font-normal">{t.description || t.type || '—'}</span>}
          secondary={
            [t.scanVerdict, t.scanSeverity, t.analysisVerdict].filter(Boolean).join(' · ') ||
            t.type
          }
          mono={false}
          className="max-w-[280px]"
        />
      ),
    },
    { key: 'status', header: 'Status', cell: (t) => <StatusBadge status={t.status} /> },
    { key: 'created', header: 'Reported', cell: (t) => <When date={t.$createdAt} /> },
  ]

  return (
    <>
      <AdminTable
        query={query}
        paging={paging}
        onPagingChange={setPaging}
        itemLabel="threats"
        emptyIcon={ShieldCheck}
        columns={columns}
        selectedId={search.threatId}
        onRowClick={(t) => setSearch({ threatId: t.$id }, { replace: false })}
        emptyTitle="No threats"
        emptyDescription="Nothing matches these filters."
        rowActions={(t) => (
          <ThreatMenu
            threat={t}
            onStatus={(next) => status.mutate({ threatId: t.$id, status: next })}
            onDelete={() => setDeleting(t)}
          />
        )}
      />
      <DeleteThreat threat={deleting} onClose={() => setDeleting(null)} />
    </>
  )
}

function ThreatMenu({
  threat,
  onStatus,
  onDelete,
}: {
  threat: Models.Threat
  onStatus: (status: ThreatStatus) => void
  onDelete: () => void
}) {
  const { openAction } = useAdminSearch()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="icon" className="h-8 w-8" aria-label="Threat actions">
          <MoreHorizontal className="h-4 w-4" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-52">
        {threat.status !== ThreatStatus.Resolved ? (
          <DropdownMenuItem onSelect={() => onStatus(ThreatStatus.Resolved)}>
            Resolve
          </DropdownMenuItem>
        ) : null}
        {threat.status !== ThreatStatus.Dismissed ? (
          <DropdownMenuItem onSelect={() => onStatus(ThreatStatus.Dismissed)}>
            Dismiss
          </DropdownMenuItem>
        ) : null}
        {threat.status !== ThreatStatus.Open ? (
          <DropdownMenuItem onSelect={() => onStatus(ThreatStatus.Open)}>
            Reopen
          </DropdownMenuItem>
        ) : null}
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={() => openAction('block', threatBlockFields(threat))}>
          Block {BLOCKABLE.has(threat.resourceType) ? singular(threat.resourceType) : 'project'}
        </DropdownMenuItem>
        {BLOCKABLE.has(threat.resourceType) && threat.resourceType !== 'projects' ? (
          <DropdownMenuItem
            onSelect={() =>
              openAction('block', {
                projectId: threat.projectId,
                resourceType: 'projects',
                reason: threat.description || undefined,
              })
            }
          >
            Block whole project
          </DropdownMenuItem>
        ) : null}
        <DropdownMenuSeparator />
        <DropdownMenuItem variant="destructive" onSelect={onDelete}>
          Delete threat
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function DeleteThreat({
  threat,
  onClose,
}: {
  threat: Models.Threat | null
  onClose: () => void
}) {
  const refresh = useAdminRefresh()
  const { search, setSearch } = useAdminSearch()
  const mutation = useMutation({
    mutationFn: (threatId: string) => sdk.forAdmin().deleteThreat({ threatId }),
    onSuccess: async (_, threatId) => {
      toast.success('Threat deleted')
      if (search.threatId === threatId) setSearch({ threatId: undefined })
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })
  return (
    <ConfirmActionDialog
      open={!!threat}
      onOpenChange={(open) => !open && onClose()}
      title="Delete threat"
      description="The record leaves the queue for good. Blocks made for it stay in place. To keep a record, resolve or dismiss it instead."
      confirmLabel="Delete"
      confirmVariant="destructive"
      isConfirming={mutation.isPending}
      onConfirm={() => threat && mutation.mutate(threat.$id)}
    />
  )
}

/** Side panel for `?threatId=`: every field the scanners and analysts left. */
export function ThreatSheet() {
  const { search, setSearch, openAction } = useAdminSearch()
  const threatId = search.threatId ?? ''
  const threat = useQuery(adminThreatQueryOptions(threatId))
  const status = useThreatStatus()
  const t = threat.data
  const open = !!threatId
  // A fresh panel each time it opens from closed (see BaseDrawer's reopen note).
  const [openCount, setOpenCount] = useState(0)
  const [wasOpen, setWasOpen] = useState(open)
  if (open !== wasOpen) {
    setWasOpen(open)
    if (open) setOpenCount((count) => count + 1)
  }

  return (
    <BaseDrawer
      key={openCount}
      open={open}
      onOpenChange={(next) => !next && setSearch({ threatId: undefined })}
      title={t ? `${capitalize(singular(t.resourceType))} threat` : 'Threat'}
      description={threatId}
    >
      <div className="space-y-5 px-6 pt-2 pb-6">
        <CopyableId id={threatId} size="sm" />
        {threat.isError ? (
          <p className="text-[13px] text-red-600 dark:text-red-400">
            This threat could not be loaded.
          </p>
        ) : !t ? (
          <p className="text-[13px] text-muted-foreground">Loading</p>
        ) : (
          <ThreatDetails
            threat={t}
            pending={status.isPending}
            onStatus={(next) => status.mutate({ threatId: t.$id, status: next })}
            onBlock={() => openAction('block', threatBlockFields(t))}
          />
        )}
      </div>
    </BaseDrawer>
  )
}

function ThreatDetails({
  threat: t,
  pending,
  onStatus,
  onBlock,
}: {
  threat: Models.Threat
  pending: boolean
  onStatus: (status: ThreatStatus) => void
  onBlock: () => void
}) {
  const names = useAdminNames({
    organizations: [t.teamId],
    users: [t.userId],
    projects: [{ organizationId: t.teamId, projectId: t.projectId }],
  })
  return (
    <>
      <div className="flex flex-wrap gap-2">
        {t.status !== ThreatStatus.Resolved ? (
          <Button size="sm" className="h-8 text-[13px]" disabled={pending} onClick={() => onStatus(ThreatStatus.Resolved)}>
            Resolve
          </Button>
        ) : null}
        {t.status !== ThreatStatus.Dismissed ? (
          <Button size="sm" variant="outline" className="h-8 text-[13px]" disabled={pending} onClick={() => onStatus(ThreatStatus.Dismissed)}>
            Dismiss
          </Button>
        ) : null}
        {t.status !== ThreatStatus.Open ? (
          <Button size="sm" variant="outline" className="h-8 text-[13px]" disabled={pending} onClick={() => onStatus(ThreatStatus.Open)}>
            Reopen
          </Button>
        ) : null}
        <Button size="sm" variant="destructive" className="h-8 text-[13px]" onClick={onBlock}>
          Block
        </Button>
      </div>
      {t.description ? (
        <p className="whitespace-pre-wrap rounded-lg border border-border bg-muted/30 px-3 py-2 text-[13px] text-foreground">
          {t.description}
        </p>
      ) : null}
      <Facts
        facts={[
          { label: 'Status', value: <StatusBadge status={t.status} /> },
          { label: 'Resource', value: <IdCell id={t.resourceId} /> },
          {
            label: 'Project',
            value: (
              <EntityLink
                entity={{
                  kind: 'project',
                  id: t.projectId,
                  name: names.project(t.projectId),
                  organizationId: t.teamId || undefined,
                }}
              />
            ),
          },
          {
            label: 'Organization',
            value: (
              <EntityLink
                entity={{ kind: 'organization', id: t.teamId, name: names.organization(t.teamId) }}
              />
            ),
          },
          {
            label: 'Owner',
            value: t.userId ? (
              <EntityLink entity={{ kind: 'user', id: t.userId, name: names.user(t.userId) }} />
            ) : null,
          },
          { label: 'Region', value: t.region || null },
          { label: 'Type', value: t.type || null },
          { label: 'Reported by', value: t.createdBy || null },
          { label: 'Reported', value: <When date={t.$createdAt} /> },
          { label: 'Resource created', value: <When date={t.resourceCreatedAt} /> },
          { label: 'Scan verdict', value: t.scanVerdict || null },
          { label: 'Scan severity', value: t.scanSeverity || null },
          { label: 'Scanned domain', value: t.scanDomain || null },
          { label: 'Scan report', value: t.scanReportId ? <IdCell id={t.scanReportId} /> : null },
          { label: 'Analysis verdict', value: t.analysisVerdict || null },
          { label: 'Hash signature', value: t.hashSignature ? <IdCell id={t.hashSignature} /> : null },
        ]}
      />
      {t.analysisFiles.length > 0 ? (
        <div className="space-y-2">
          <p className="text-[12px] font-semibold uppercase tracking-wider text-muted-foreground">
            Analyzed files
          </p>
          <ul className="space-y-1 font-mono text-[12px] text-muted-foreground">
            {t.analysisFiles.map((file) => (
              <li key={file} className="truncate">
                {file}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </>
  )
}
