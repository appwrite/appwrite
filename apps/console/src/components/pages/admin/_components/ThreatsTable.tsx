import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ComponentType,
  type ReactNode,
} from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import {
  AppwriteException,
  BlockResourceType,
  ThreatStatus,
  type Models,
} from '@appwrite.io/console'
import {
  Boxes,
  Building2,
  Check,
  ChevronDown,
  ChevronUp,
  RotateCcw,
  ShieldBan,
  ShieldCheck,
  Trash2,
  UserRound,
  X,
  type LucideIcon,
} from 'lucide-react'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { Checkbox } from '@/components/ui/checkbox'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import { sdk } from '@/lib/appwrite/sdk'
import { adminEntityPath, type AdminEntity } from '@/lib/admin/entities'
import type { AdminActionSearch } from '@/lib/admin/search'
import {
  updateConsoleUserStatus,
  updateOrganizationStatus,
} from '@/lib/react-query/hooks/manager'
import {
  adminThreatQueryOptions,
  adminThreatsQueryOptions,
  useAdminRefresh,
  type AdminThreatFilters,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { ActionDialog, toastActionError } from '../actions/ActionDialog'
import {
  AdminTable,
  useAdminPaging,
  useAdminSelection,
  type AdminColumn,
} from './AdminTable'
import {
  EntityLink,
  Facts,
  IdCell,
  RESOURCE_ICONS,
  ResourceCell,
  SeverityBadge,
  Stacked,
  StatusBadge,
  useAdminNames,
  When,
} from './Cells'
import { PANE_BUTTON_CLASSNAME } from './Pane'
import type { AdminMenu } from './RowMenu'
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

const STATUS_DONE: Record<ThreatStatus, string> = {
  [ThreatStatus.Open]: 'reopened',
  [ThreatStatus.Resolved]: 'resolved',
  [ThreatStatus.Dismissed]: 'dismissed',
}

function useThreatStatus() {
  const refresh = useAdminRefresh()
  return useMutation({
    mutationFn: (args: { threatId: string; status: ThreatStatus }) =>
      sdk.forAdmin().updateThreatStatus(args),
    onSuccess: async (_, args) => {
      toast.success(`Threat ${STATUS_DONE[args.status]}`)
      await refresh()
    },
    onError: toastActionError,
  })
}

function plural(count: number, word: string) {
  return `${count} ${word}${count === 1 ? '' : 's'}`
}

/** What Block and resolve can block for a threat. */
export type ThreatBlockTarget = 'user' | 'project' | 'organization' | 'resource'

/** Owner, project and organization: everything the threat came from. */
const DEFAULT_BLOCK_TARGETS: ThreatBlockTarget[] = ['user', 'project', 'organization']

/** A threat's resource when it can be blocked on its own, inside its project. */
function ownResource(threat: Models.Threat) {
  return BLOCKABLE.has(threat.resourceType) && threat.resourceType !== 'projects'
}

/**
 * The blocks `targets` place for a threat, keyed so one shared by several
 * threats (their owner, say) is placed once.
 */
function threatBlocks(threat: Models.Threat, targets: ThreatBlockTarget[]) {
  const reason = threat.description || undefined
  const blocks: { key: string; place: () => Promise<unknown> }[] = []
  for (const target of targets) {
    if (target === 'user' && threat.userId) {
      blocks.push({
        key: `user:${threat.userId}`,
        place: () => updateConsoleUserStatus({ userId: threat.userId, status: false, reason }),
      })
    }
    if (target === 'organization') {
      blocks.push({
        key: `organization:${threat.teamId}`,
        place: () => updateOrganizationStatus({ teamId: threat.teamId, status: false, reason }),
      })
    }
    if (target === 'project') {
      blocks.push({
        key: `project:${threat.projectId}`,
        place: () =>
          sdk.forAdmin().createBlock({
            projectId: threat.projectId,
            resourceType: BlockResourceType.Projects,
            reason,
          }),
      })
    }
    if (target === 'resource' && ownResource(threat)) {
      blocks.push({
        key: `resource:${threat.projectId}:${threat.resourceType}:${threat.resourceId}`,
        place: () =>
          sdk.forAdmin().createBlock({
            projectId: threat.projectId,
            resourceType: threat.resourceType as BlockResourceType,
            resourceId: threat.resourceId,
            reason,
          }),
      })
    }
  }
  return blocks
}

/** A block that is in place already counts as placed. */
function alreadyBlocked(error: unknown) {
  return error instanceof AppwriteException && error.code === 409
}

/**
 * Sets the status of several threats at once. With `block`, first places
 * those blocks for each threat (each shared one once), and changes only the
 * threats whose blocks are all in place.
 */
function useBulkThreats() {
  const refresh = useAdminRefresh()
  return useMutation({
    mutationFn: async (args: {
      threats: Models.Threat[]
      status: ThreatStatus
      block?: ThreatBlockTarget[]
    }) => {
      const blocks = new Map<string, () => Promise<unknown>>()
      for (const threat of args.threats) {
        for (const block of threatBlocks(threat, args.block ?? [])) {
          if (!blocks.has(block.key)) blocks.set(block.key, block.place)
        }
      }
      const failed = new Set<string>()
      let error: unknown
      const placed = await Promise.allSettled([...blocks.values()].map((place) => place()))
      ;[...blocks.keys()].forEach((key, index) => {
        const result = placed[index]
        if (result?.status === 'rejected' && !alreadyBlocked(result.reason)) {
          failed.add(key)
          error ??= result.reason
        }
      })
      const threats = args.threats.filter((threat) =>
        threatBlocks(threat, args.block ?? []).every((block) => !failed.has(block.key)),
      )
      const results = await Promise.allSettled(
        threats.map((threat) =>
          sdk.forAdmin().updateThreatStatus({ threatId: threat.$id, status: args.status }),
        ),
      )
      const done = results.filter((result) => result.status === 'fulfilled').length
      for (const result of results) {
        if (result.status === 'rejected') error ??= result.reason
      }
      return { done, failed: args.threats.length - done, error }
    },
    onSuccess: async (result, args) => {
      const verb = args.block?.length ? `blocked and ${STATUS_DONE[args.status]}` : STATUS_DONE[args.status]
      if (result.failed === 0) {
        toast.success(`${plural(result.done, 'threat')} ${verb}`)
      } else {
        toast.error(
          `${result.done} ${verb}, ${result.failed} failed`,
          { description: result.error instanceof Error ? result.error.message : undefined },
        )
      }
      await refresh()
    },
    onError: toastActionError,
  })
}

type ThreatQueue = { ids: string[]; setIds: (ids: string[]) => void }

const ThreatQueueContext = createContext<ThreatQueue | null>(null)

/**
 * The threat list on screen, in its order, so the threat panel can step to
 * the next one and back.
 */
export function ThreatQueueProvider({ children }: { children: ReactNode }) {
  const [ids, setIds] = useState<string[]>([])
  const value = useMemo(() => ({ ids, setIds }), [ids])
  return (
    <ThreatQueueContext.Provider value={value}>{children}</ThreatQueueContext.Provider>
  )
}

/** A key shown beside the action it runs. */
function Key({ children }: { children: string }) {
  return (
    <kbd className="ms-1 rounded border border-current/25 px-1 font-mono text-[10px] leading-4 opacity-70">
      {children}
    </kbd>
  )
}

/** An icon button with its name in a tooltip; `hidden` keeps its place. */
function QuickAction({
  label,
  icon: Icon,
  onClick,
  hidden,
  disabled,
}: {
  label: string
  icon: ComponentType<{ className?: string }>
  onClick: () => void
  hidden?: boolean
  disabled?: boolean
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          className={cn('h-8 w-8', hidden && 'invisible')}
          aria-label={label}
          aria-hidden={hidden || undefined}
          tabIndex={hidden ? -1 : undefined}
          disabled={disabled}
          onClick={onClick}
        >
          <Icon className="h-4 w-4" />
        </Button>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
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
  hide?: ('project' | 'organization' | 'status')[]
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
  const navigate = useNavigate()
  const { search, setSearch } = useAdminSearch()
  const status = useThreatStatus()
  const bulk = useBulkThreats()
  const [deleting, setDeleting] = useState<Models.Threat | null>(null)
  const [blocking, setBlocking] = useState<Models.Threat[]>([])
  const [selected, setSelected] = useAdminSelection([filters, paging])

  // Share the order on screen with the threat panel.
  const setQueue = useContext(ThreatQueueContext)?.setIds
  const order = rows.map((t) => t.$id).join(',')
  useEffect(() => {
    setQueue?.(order ? order.split(',') : [])
  }, [order, setQueue])
  useEffect(() => () => setQueue?.([]), [setQueue])

  const setStatus = (threats: Models.Threat[], next: ThreatStatus) =>
    bulk.mutate({ threats, status: next }, { onSuccess: () => setSelected([]) })

  const threatMenu = (t: Models.Threat): AdminMenu => {
    const open = (entity: AdminEntity) => () => void navigate({ href: adminEntityPath(entity) })
    const change = (next: ThreatStatus) => () => status.mutate({ threatId: t.$id, status: next })
    return {
      noun: 'threat',
      tabs: [
        { label: 'Project', icon: Boxes, onSelect: open({ kind: 'project', id: t.projectId, organizationId: t.teamId }) },
        { label: 'Organization', icon: Building2, onSelect: open({ kind: 'organization', id: t.teamId }) },
        ...(t.userId
          ? [{ label: 'Owner', icon: UserRound, onSelect: open({ kind: 'user', id: t.userId }) }]
          : []),
      ],
      actions: [
        ...(t.status !== ThreatStatus.Resolved ? [{ label: 'Resolve', icon: Check, onSelect: change(ThreatStatus.Resolved) }] : []),
        ...(t.status !== ThreatStatus.Dismissed ? [{ label: 'Dismiss', icon: X, onSelect: change(ThreatStatus.Dismissed) }] : []),
        ...(t.status !== ThreatStatus.Open ? [{ label: 'Reopen', icon: RotateCcw, onSelect: change(ThreatStatus.Open) }] : []),
      ],
      copy: {
        id: t.$id,
        values: [
          { label: 'resource ID', value: t.resourceId },
          { label: 'project ID', value: t.projectId },
          { label: 'organization ID', value: t.teamId },
        ],
        json: () => t,
      },
      href: `/admin/threats?status=all&threatId=${encodeURIComponent(t.$id)}`,
      last: [
        { label: 'Block and resolve', icon: ShieldBan, onSelect: () => setBlocking([t]) },
        { label: 'Delete', icon: Trash2, onSelect: () => setDeleting(t) },
      ],
    }
  }

  const columns: AdminColumn<Models.Threat>[] = [
    {
      key: 'resource',
      header: 'Resource',
      cell: (t) => (
        <ResourceCell type={t.resourceType} secondary={t.resourceId} className="max-w-[240px]" />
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
                withIcon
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
                withIcon
              />
            ),
          },
        ]),
    {
      key: 'finding',
      header: 'Finding',
      cell: (t) => (
        <div className="flex min-w-0 items-center gap-2">
          <SeverityBadge severity={t.scanSeverity} />
          <Stacked
            primary={<span className="font-normal">{t.description || t.type || '—'}</span>}
            secondary={
              [t.scanVerdict, t.analysisVerdict].filter(Boolean).join(' · ') || t.type
            }
            mono={false}
            className="max-w-[280px]"
          />
        </div>
      ),
    },
    ...(hide.includes('status')
      ? []
      : [{ key: 'status', header: 'Status', cell: (t: Models.Threat) => <StatusBadge status={t.status} /> }]),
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
        selection={{
          ids: selected,
          onChange: setSelected,
          bar: (picked) => (
            <div className="flex h-full min-w-0 items-center gap-2">
              <span className="text-[13px] font-medium tabular-nums text-foreground">
                {picked.length} selected
              </span>
              <Button
                variant="ghost"
                size="sm"
                className={PANE_BUTTON_CLASSNAME}
                onClick={() => setSelected([])}
              >
                Clear
              </Button>
              <div className="ms-auto flex items-center gap-2">
                {picked.some((t) => t.status !== ThreatStatus.Resolved) ? (
                  <Button
                    size="sm"
                    variant="outline"
                    className={PANE_BUTTON_CLASSNAME}
                    disabled={bulk.isPending}
                    onClick={() => setStatus(picked, ThreatStatus.Resolved)}
                  >
                    <Check className="h-3.5 w-3.5" />
                    Resolve
                  </Button>
                ) : null}
                {picked.some((t) => t.status !== ThreatStatus.Dismissed) ? (
                  <Button
                    size="sm"
                    variant="outline"
                    className={PANE_BUTTON_CLASSNAME}
                    disabled={bulk.isPending}
                    onClick={() => setStatus(picked, ThreatStatus.Dismissed)}
                  >
                    <X className="h-3.5 w-3.5" />
                    Dismiss
                  </Button>
                ) : null}
                {picked.some((t) => t.status !== ThreatStatus.Open) ? (
                  <Button
                    size="sm"
                    variant="outline"
                    className={PANE_BUTTON_CLASSNAME}
                    disabled={bulk.isPending}
                    onClick={() => setStatus(picked, ThreatStatus.Open)}
                  >
                    Reopen
                  </Button>
                ) : null}
                <Button
                  size="sm"
                  variant="destructive"
                  className={PANE_BUTTON_CLASSNAME}
                  disabled={bulk.isPending}
                  onClick={() => setBlocking(picked)}
                >
                  <ShieldBan className="h-3.5 w-3.5" />
                  Block and resolve
                </Button>
              </div>
            </div>
          ),
        }}
        rowActionsClassName="w-[164px]"
        rowMenu={(t) => threatMenu(t)}
        rowActions={(t) => {
          const busy = status.isPending && status.variables?.threatId === t.$id
          return (
            <div className="flex items-center justify-end gap-0.5">
              <QuickAction
                label="Resolve"
                icon={Check}
                hidden={t.status === ThreatStatus.Resolved}
                disabled={busy}
                onClick={() => status.mutate({ threatId: t.$id, status: ThreatStatus.Resolved })}
              />
              <QuickAction
                label="Dismiss"
                icon={X}
                hidden={t.status === ThreatStatus.Dismissed}
                disabled={busy}
                onClick={() => status.mutate({ threatId: t.$id, status: ThreatStatus.Dismissed })}
              />
              <QuickAction
                label="Block and resolve"
                icon={ShieldBan}
                onClick={() => setBlocking([t])}
              />
            </div>
          )
        }}
      />
      <DeleteThreat threat={deleting} onClose={() => setDeleting(null)} />
      <BlockAndResolve
        threats={blocking}
        onClose={() => setBlocking([])}
        onDone={() => setSelected([])}
      />
    </>
  )
}

/**
 * Blocks what some threats came from, then resolves them. Owner, project and
 * organization are picked to start with; the resource alone is one click
 * away, for a project that is otherwise fine.
 */
function BlockAndResolve({
  threats,
  onClose,
  onDone,
}: {
  threats: Models.Threat[]
  onClose: () => void
  onDone?: () => void
}) {
  if (threats.length === 0) return null
  return <BlockAndResolveDialog threats={threats} onClose={onClose} onDone={onDone} />
}

function BlockAndResolveDialog({
  threats,
  onClose,
  onDone,
}: {
  threats: Models.Threat[]
  onClose: () => void
  onDone?: () => void
}) {
  const bulk = useBulkThreats()
  const [targets, setTargets] = useState<ThreatBlockTarget[]>(DEFAULT_BLOCK_TARGETS)
  const one = threats.length === 1 ? threats[0] : undefined
  const names = useAdminNames({
    users: one ? [one.userId] : [],
    organizations: one ? [one.teamId] : [],
    projects: one ? [{ organizationId: one.teamId, projectId: one.projectId }] : [],
  })
  const distinct = (key: (threat: Models.Threat) => string | false) =>
    new Set(threats.map(key).filter(Boolean)).size
  const resourceType = one && ownResource(one) ? singular(one.resourceType) : 'resource'

  const options: {
    target: ThreatBlockTarget
    label: string
    icon: LucideIcon
    /** Who or what it blocks: a name for one threat, a count for several. */
    subject: string
    hint: string
    count: number
  }[] = [
    {
      target: 'user',
      label: 'Owner account',
      icon: UserRound,
      subject: one ? (names.user(one.userId) ?? one.userId) : plural(distinct((t) => t.userId), 'account'),
      hint: 'They can no longer use the Console.',
      count: distinct((t) => t.userId),
    },
    {
      target: 'project',
      label: 'Project',
      icon: Boxes,
      subject: one ? (names.project(one.projectId) ?? one.projectId) : plural(distinct((t) => t.projectId), 'project'),
      hint: 'Refuses every request to the project.',
      count: distinct((t) => t.projectId),
    },
    {
      target: 'organization',
      label: 'Organization',
      icon: Building2,
      subject: one ? (names.organization(one.teamId) ?? one.teamId) : plural(distinct((t) => t.teamId), 'organization'),
      hint: 'Stops every project in it.',
      count: distinct((t) => t.teamId),
    },
    {
      target: 'resource',
      label: one ? `This ${resourceType} only` : 'Resources only',
      icon: (one && RESOURCE_ICONS[one.resourceType]) || ShieldBan,
      subject: one ? one.resourceId : plural(distinct((t) => ownResource(t) && `${t.projectId}:${t.resourceId}`), 'resource'),
      hint: 'Leaves the rest of the project running.',
      count: distinct((t) => ownResource(t) && `${t.projectId}:${t.resourceId}`),
    },
  ]
  const available = options.filter((option) => option.count > 0)
  const picked = targets.filter((target) => available.some((option) => option.target === target))
  const toggle = (target: ThreatBlockTarget) =>
    setTargets((current) =>
      current.includes(target) ? current.filter((item) => item !== target) : [...current, target],
    )

  return (
    <ActionDialog
      title={one ? 'Block and resolve' : `Block and resolve ${plural(threats.length, 'threat')}`}
      description={`Blocks what you pick, then resolves ${one ? 'the threat' : 'the threats'}. Owners see the block, not the reason, which is ${one ? "the threat's description" : "each threat's description"}.`}
      confirmLabel="Block and resolve"
      destructive
      pending={bulk.isPending}
      disabled={picked.length === 0}
      onClose={onClose}
      onConfirm={() =>
        bulk.mutate(
          { threats, status: ThreatStatus.Resolved, block: picked },
          {
            onSuccess: () => {
              onDone?.()
              onClose()
            },
          },
        )
      }
    >
      <div className="divide-y divide-border overflow-hidden rounded-lg border border-border">
        {options.map((option) => {
          const off = option.count === 0
          const on = !off && picked.includes(option.target)
          return (
            <label
              key={option.target}
              className={cn(
                'flex items-start gap-3 px-3 py-2.5',
                off ? 'cursor-not-allowed opacity-50' : 'cursor-pointer hover:bg-muted/40',
              )}
            >
              <Checkbox
                className="mt-0.5"
                checked={on}
                disabled={off}
                onCheckedChange={() => toggle(option.target)}
                aria-label={option.label}
              />
              <option.icon className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
              <span className="min-w-0 flex-1">
                <span className="flex items-baseline justify-between gap-3">
                  <span className="text-[13px] font-medium text-foreground">{option.label}</span>
                  <span className="min-w-0 truncate text-[12px] text-muted-foreground">
                    {off ? 'None' : option.subject}
                  </span>
                </span>
                <span className="block text-[12px] text-muted-foreground">{option.hint}</span>
              </span>
            </label>
          )
        })}
      </div>
    </ActionDialog>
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

/**
 * Side panel for `?threatId=`: every field the scanners and analysts left.
 * Opened from a list, it steps through that list (J and K), and moves on to
 * the next threat after each action (R, D, B), so a queue is worked from the
 * keyboard.
 */
export function ThreatSheet() {
  const { search, setSearch, openAction } = useAdminSearch()
  const threatId = search.threatId ?? ''
  const threat = useQuery(adminThreatQueryOptions(threatId))
  const status = useThreatStatus()
  const [blocking, setBlocking] = useState<Models.Threat[]>([])
  const t = threat.data
  const open = !!threatId
  const ids = useContext(ThreatQueueContext)?.ids ?? []
  const index = ids.indexOf(threatId)
  const previous = index > 0 ? ids[index - 1] : undefined
  const next = index >= 0 ? ids[index + 1] : undefined
  const go = (id: string | undefined) => setSearch({ threatId: id }, { replace: true })
  // Once acted on, the threat leaves the open queue: show the next one, or
  // close at the end of the page.
  const setStatus = (nextStatus: ThreatStatus) => {
    if (!t) return
    status.mutate({ threatId: t.$id, status: nextStatus }, { onSuccess: () => go(next) })
  }
  const keys = open && !!t && !search.action && blocking.length === 0 && !status.isPending
  useKeyboardShortcut('j', () => next && go(next), { enabled: keys })
  useKeyboardShortcut('k', () => previous && go(previous), { enabled: keys })
  useKeyboardShortcut(
    'r',
    () => t?.status !== ThreatStatus.Resolved && setStatus(ThreatStatus.Resolved),
    { enabled: keys },
  )
  useKeyboardShortcut(
    'd',
    () => t?.status !== ThreatStatus.Dismissed && setStatus(ThreatStatus.Dismissed),
    { enabled: keys },
  )
  useKeyboardShortcut('b', () => t && setBlocking([t]), { enabled: keys })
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
      headerActions={
        index >= 0 ? (
          <div className="flex items-center gap-1">
            <span className="me-1 text-[12px] tabular-nums text-muted-foreground">
              {index + 1} of {ids.length}
            </span>
            <QuickAction
              label="Previous (K)"
              icon={ChevronUp}
              disabled={!previous}
              onClick={() => go(previous)}
            />
            <QuickAction
              label="Next (J)"
              icon={ChevronDown}
              disabled={!next}
              onClick={() => go(next)}
            />
          </div>
        ) : undefined
      }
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
            onStatus={setStatus}
            onBlockAndResolve={() => setBlocking([t])}
            onBlock={() => openAction('block', threatBlockFields(t))}
          />
        )}
      </div>
      <BlockAndResolve
        threats={blocking}
        onClose={() => setBlocking([])}
        onDone={() => go(next)}
      />
    </BaseDrawer>
  )
}

function ThreatDetails({
  threat: t,
  pending,
  onStatus,
  onBlockAndResolve,
  onBlock,
}: {
  threat: Models.Threat
  pending: boolean
  onStatus: (status: ThreatStatus) => void
  onBlockAndResolve: () => void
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
            <Key>R</Key>
          </Button>
        ) : null}
        {t.status !== ThreatStatus.Dismissed ? (
          <Button size="sm" variant="outline" className="h-8 text-[13px]" disabled={pending} onClick={() => onStatus(ThreatStatus.Dismissed)}>
            Dismiss
            <Key>D</Key>
          </Button>
        ) : null}
        {t.status !== ThreatStatus.Open ? (
          <Button size="sm" variant="outline" className="h-8 text-[13px]" disabled={pending} onClick={() => onStatus(ThreatStatus.Open)}>
            Reopen
          </Button>
        ) : null}
        <Button size="sm" variant="destructive" className="h-8 text-[13px]" onClick={onBlockAndResolve}>
          Block and resolve
          <Key>B</Key>
        </Button>
        <Button size="sm" variant="outline" className="h-8 text-[13px]" onClick={onBlock}>
          Block…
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
