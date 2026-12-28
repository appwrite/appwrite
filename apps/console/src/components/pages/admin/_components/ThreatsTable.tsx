import {
  createContext,
  useContext,
  useEffect,
  useId,
  useMemo,
  useState,
  type ComponentType,
  type ReactNode,
} from 'react'
import { useMutation, useQueries, useQuery } from '@tanstack/react-query'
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
  TriangleAlert,
  UserRound,
  Users,
  X,
  type LucideIcon,
} from 'lucide-react'
import { toast } from 'sonner'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { ConfirmActionDialog } from '@/components/global/shared/ConfirmActionDialog'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { Checkbox } from '@/components/ui/checkbox'
import { useKeyboardShortcut } from '@/hooks/use-keyboard-shortcuts'
import { sdk } from '@/lib/appwrite/sdk'
import { adminEntityPath, type AdminEntity } from '@/lib/admin/entities'
import {
  updateConsoleUserStatus,
  updateOrganizationStatus,
} from '@/lib/react-query/hooks/manager'
import {
  adminOrganizationActorsQueryOptions,
  adminThreatQueryOptions,
  adminThreatsQueryOptions,
  useAdminRefresh,
  type AdminThreatFilters,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { getBillingPlanDisplayLabel, isPayingTier } from '@/lib/utils/plan-filter'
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
  PlanBadge,
  RESOURCE_ICONS,
  ResourceCell,
  SeverityBadge,
  Stacked,
  StatusBadge,
  useAdminNames,
  When,
} from './Cells'
import type { AdminMenu } from './RowMenu'
import { useAdminSearch } from './use-admin-search'

const BLOCKABLE = new Set<string>(Object.values(BlockResourceType))

function singular(type: string) {
  return type.endsWith('s') ? type.slice(0, -1) : type
}

function capitalize(value: string) {
  return value.charAt(0).toUpperCase() + value.slice(1)
}

const STATUS_DONE: Record<ThreatStatus, string> = {
  [ThreatStatus.Open]: 'reopened',
  [ThreatStatus.Resolved]: 'resolved',
  [ThreatStatus.Dismissed]: 'dismissed',
}

/**
 * Sets one threat's status. `quiet` skips the success toast where the screen
 * already shows the change: the threat panel moves on, and a toast there
 * would cover its decision bar.
 */
function useThreatStatus({ quiet = false }: { quiet?: boolean } = {}) {
  const refresh = useAdminRefresh()
  return useMutation({
    mutationFn: (args: { threatId: string; status: ThreatStatus }) =>
      sdk.forAdmin().updateThreatStatus(args),
    onSuccess: async (_, args) => {
      if (!quiet) toast.success(`Threat ${STATUS_DONE[args.status]}`)
      await refresh()
    },
    onError: toastActionError,
  })
}

function plural(count: number, word: string) {
  return `${count} ${word}${count === 1 ? '' : 's'}`
}

/** What Block and resolve can block for a threat, besides Console accounts. */
type ThreatBlockTarget = 'project' | 'organization' | 'resource'

/** Where the threat came from. Every account in reach is picked too. */
const DEFAULT_BLOCK_TARGETS: ThreatBlockTarget[] = ['project', 'organization']

/** What to block for each threat, with the Console accounts picked for it. */
type ThreatBlockPlan = {
  targets: ThreatBlockTarget[]
  users: (threat: Models.Threat) => string[]
}

/** Cloud keeps at most this many characters of an organization block's reason. */
const ORGANIZATION_REASON_LENGTH = 255

/** A threat's description, cut to what an organization block keeps. */
function organizationReason(reason: string | undefined) {
  const chars = Array.from(reason ?? '')
  if (chars.length <= ORGANIZATION_REASON_LENGTH) return reason
  return `${chars.slice(0, ORGANIZATION_REASON_LENGTH - 1).join('')}…`
}

/** A threat's resource when it can be blocked on its own, inside its project. */
function ownResource(threat: Models.Threat) {
  return BLOCKABLE.has(threat.resourceType) && threat.resourceType !== 'projects'
}

/**
 * The blocks a plan places for a threat, keyed so one shared by several
 * threats (an account, say) is placed once.
 */
function threatBlocks(threat: Models.Threat, plan: ThreatBlockPlan | undefined) {
  if (!plan) return []
  const reason = threat.description || undefined
  const blocks: { key: string; place: () => Promise<unknown> }[] = plan
    .users(threat)
    .map((userId) => ({
      key: `user:${userId}`,
      place: () => updateConsoleUserStatus({ userId, status: false, reason }),
    }))
  for (const target of plan.targets) {
    if (target === 'organization') {
      blocks.push({
        key: `organization:${threat.teamId}`,
        place: () =>
          updateOrganizationStatus({
            teamId: threat.teamId,
            status: false,
            reason: organizationReason(reason),
          }),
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
      block?: ThreatBlockPlan
    }) => {
      const blocks = new Map<string, () => Promise<unknown>>()
      for (const threat of args.threats) {
        for (const block of threatBlocks(threat, args.block)) {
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
        threatBlocks(threat, args.block).every((block) => !failed.has(block.key)),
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
      const verb = args.block ? `blocked and ${STATUS_DONE[args.status]}` : STATUS_DONE[args.status]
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
                  blocked: names.blocked.project(t.projectId),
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
            cell: (t: Models.Threat) => {
              const plan = names.organizationPlan(t.teamId)
              return (
                <div className="flex min-w-0 items-center gap-2">
                  <EntityLink
                    entity={{
                  kind: 'organization',
                  id: t.teamId,
                  name: names.organization(t.teamId),
                  blocked: names.blocked.organization(t.teamId),
                }}
                    withIcon
                  />
                  {plan ? <PlanBadge plan={plan} /> : null}
                </div>
              )
            },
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
            <>
              {picked.some((t) => t.status !== ThreatStatus.Resolved) ? (
                <Button
                  size="sm"
                  variant="outline"
                  className="h-8 gap-2"
                  disabled={bulk.isPending}
                  onClick={() => setStatus(picked, ThreatStatus.Resolved)}
                >
                  <Check className="h-4 w-4" />
                  Resolve
                </Button>
              ) : null}
              {picked.some((t) => t.status !== ThreatStatus.Dismissed) ? (
                <Button
                  size="sm"
                  variant="outline"
                  className="h-8 gap-2"
                  disabled={bulk.isPending}
                  onClick={() => setStatus(picked, ThreatStatus.Dismissed)}
                >
                  <X className="h-4 w-4" />
                  Dismiss
                </Button>
              ) : null}
              {picked.some((t) => t.status !== ThreatStatus.Open) ? (
                <Button
                  size="sm"
                  variant="outline"
                  className="h-8 gap-2"
                  disabled={bulk.isPending}
                  onClick={() => setStatus(picked, ThreatStatus.Open)}
                >
                  <RotateCcw className="h-4 w-4" />
                  Reopen
                </Button>
              ) : null}
              <Button
                size="sm"
                variant="destructive"
                className="h-8 gap-2"
                disabled={bulk.isPending}
                onClick={() => setBlocking(picked)}
              >
                <ShieldBan className="h-4 w-4" />
                Block and resolve
              </Button>
            </>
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
 * Blocks what some threats came from, then resolves them. The project, the
 * organization and every account in reach are picked to start with; the
 * resource alone is one click away, for a project that is otherwise fine.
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

/** A Console account Block and resolve can block. */
type ThreatAccount = {
  id: string
  name: string
  email: string
  /** Owns one of the threats' organizations. */
  owner: boolean
  /** The threats' organizations it is a confirmed member of. */
  teamIds: string[]
}

/**
 * The accounts behind some threats: every confirmed member of their
 * organizations, owners first, and the account that made each resource when
 * it is no longer a member.
 */
function useThreatAccounts(threats: Models.Threat[]) {
  const teamIds = [...new Set(threats.map((t) => t.teamId).filter(Boolean))]
  const makers = [...new Set(threats.map((t) => t.userId).filter(Boolean))]
  const members = useQueries({
    queries: teamIds.map((teamId) => adminOrganizationActorsQueryOptions(teamId)),
  })
  const names = useAdminNames({ users: makers })

  const accounts = new Map<string, ThreatAccount>()
  teamIds.forEach((teamId, index) => {
    for (const member of members[index]?.data ?? []) {
      const account = accounts.get(member.userId) ?? {
        id: member.userId,
        name: member.userName || member.userEmail || member.userId,
        email: member.userName ? member.userEmail : '',
        owner: false,
        teamIds: [],
      }
      account.owner ||= member.roles.includes('owner')
      account.teamIds.push(teamId)
      accounts.set(member.userId, account)
    }
  })
  for (const id of makers) {
    if (!accounts.has(id)) {
      accounts.set(id, { id, name: names.user(id) ?? id, email: '', owner: false, teamIds: [] })
    }
  }
  return {
    accounts: [...accounts.values()].sort((a, b) => Number(b.owner) - Number(a.owner)),
    loading: members.some((query) => query.isPending),
    failed: members.some((query) => query.isError),
  }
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
  // Accounts arrive after the dialog opens, so it keeps the ones left out.
  const [spared, setSpared] = useState<Set<string>>(new Set())
  const one = threats.length === 1 ? threats[0] : undefined
  const organizations = [...new Set(threats.map((t) => t.teamId).filter(Boolean))]
  const names = useAdminNames({
    organizations,
    projects: one ? [{ organizationId: one.teamId, projectId: one.projectId }] : [],
  })
  const paying = organizations.filter((id) => isPayingTier(names.organizationPlan(id)))
  const { accounts, loading, failed } = useThreatAccounts(threats)
  const blocked = accounts.filter((account) => !spared.has(account.id))
  const distinct = (key: (threat: Models.Threat) => string | false) =>
    new Set(threats.map(key).filter(Boolean)).size
  const resourceType = one && ownResource(one) ? singular(one.resourceType) : 'resource'

  const options: {
    target: ThreatBlockTarget
    label: string
    icon: LucideIcon
    /** What it blocks: a name for one threat, a count for several. */
    subject: string
    hint: string
    count: number
  }[] = [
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
  const spare = (id: string) =>
    setSpared((current) => {
      const next = new Set(current)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  const all = accounts.length > 0 && blocked.length === accounts.length
  const users = (threat: Models.Threat) =>
    blocked
      .filter((account) => account.teamIds.includes(threat.teamId) || account.id === threat.userId)
      .map((account) => account.id)

  return (
    <ActionDialog
      title={one ? 'Block and resolve' : `Block and resolve ${plural(threats.length, 'threat')}`}
      description={`Blocks what you pick, then resolves ${one ? 'the threat' : 'the threats'}. Owners see the block, not the reason, which is ${one ? "the threat's description" : "each threat's description"}.`}
      confirmLabel="Block and resolve"
      destructive
      pending={bulk.isPending}
      disabled={loading || (picked.length === 0 && blocked.length === 0)}
      onClose={onClose}
      onConfirm={() =>
        bulk.mutate(
          { threats, status: ThreatStatus.Resolved, block: { targets: picked, users } },
          {
            onSuccess: () => {
              onDone?.()
              onClose()
            },
          },
        )
      }
    >
      {paying.length > 0 ? (
        <PayingCustomers
          organizations={paying.map((id) => ({
            name: names.organization(id) ?? id,
            plan: getBillingPlanDisplayLabel(names.organizationPlan(id)),
          }))}
          of={organizations.length}
          findings={threats.length}
        />
      ) : null}
      <div className="divide-y divide-border overflow-hidden rounded-lg border border-border">
        <div>
          <BlockOption
            label="Accounts"
            icon={Users}
            subject={
              loading
                ? 'Loading'
                : accounts.length === 0
                  ? 'None'
                  : `${blocked.length} of ${plural(accounts.length, 'account')}`
            }
            hint={
              failed
                ? 'Some members could not be loaded.'
                : `Every member of ${one ? 'the organization' : 'their organizations'}. They can no longer use the Console.`
            }
            checked={all ? true : blocked.length > 0 ? 'indeterminate' : false}
            disabled={loading || accounts.length === 0}
            onCheckedChange={() => setSpared(all ? new Set(accounts.map((a) => a.id)) : new Set())}
          />
          {accounts.length > 0 ? (
            <ul aria-label="Accounts" className="max-h-44 overflow-y-auto overscroll-auto pb-1.5">
              {accounts.map((account) => (
                <li key={account.id}>
                  <label className="flex cursor-pointer items-center gap-3 py-1.5 ps-10 pe-3 hover:bg-muted/40">
                    <Checkbox
                      checked={!spared.has(account.id)}
                      onCheckedChange={() => spare(account.id)}
                      aria-label={account.name}
                    />
                    <span className="min-w-0 flex-1 truncate text-[13px] text-foreground">
                      {account.name}
                      {account.email ? (
                        <span className="ms-2 text-[12px] text-muted-foreground">{account.email}</span>
                      ) : null}
                    </span>
                    <span className="shrink-0 text-[12px] text-muted-foreground">
                      {account.owner ? 'Owner' : account.teamIds.length > 0 ? 'Member' : 'Made the resource'}
                    </span>
                  </label>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
        {options.map((option) => (
          <BlockOption
            key={option.target}
            label={option.label}
            icon={option.icon}
            subject={option.count === 0 ? 'None' : option.subject}
            hint={option.hint}
            checked={option.count > 0 && picked.includes(option.target)}
            disabled={option.count === 0}
            onCheckedChange={() => toggle(option.target)}
          />
        ))}
      </div>
    </ActionDialog>
  )
}

/**
 * Asks for care before blocking organizations that pay: a block stops a
 * customer's projects, and a wrong one costs their trust and revenue.
 */
export function PayingCustomers({
  organizations,
  of,
  findings,
}: {
  organizations: { name: string; plan: string }[]
  /** Organizations being blocked, paying or not. */
  of: number
  /** Threat findings behind the block; without them, the abuse in general. */
  findings?: number
}) {
  const [first] = organizations
  const alone = organizations.length === 1
  const shown = organizations.slice(0, 3).map((org) => `${org.name} (${org.plan})`)
  const more = organizations.length - shown.length
  return (
    <Alert className="border-amber-500/30 bg-transparent">
      <TriangleAlert className="text-amber-600 dark:text-amber-400" />
      <AlertTitle className="text-[13px] font-medium text-amber-700 dark:text-amber-400">
        {alone
          ? `${first.name} pays for ${first.plan}`
          : `${organizations.length} of ${plural(of, 'organization')} pay`}
      </AlertTitle>
      <AlertDescription className="text-[12px] leading-snug text-muted-foreground">
        {alone ? null : (
          <p>{shown.join(', ') + (more > 0 ? `, and ${more} more` : '')}.</p>
        )}
        <p>
          {findings === undefined
            ? 'Blocking stops a paying customer. Make sure the abuse is real before you go on.'
            : `Blocking stops a paying customer. Make sure the ${findings === 1 ? 'finding is' : 'findings are'} real before you go on.`}
        </p>
      </AlertDescription>
    </Alert>
  )
}

/** One thing Block and resolve can block, with what it is and what it does. */
function BlockOption({
  label,
  icon: Icon,
  subject,
  hint,
  checked,
  disabled,
  onCheckedChange,
}: {
  label: string
  icon: LucideIcon
  subject: string
  hint: string
  checked: boolean | 'indeterminate'
  disabled: boolean
  onCheckedChange: () => void
}) {
  return (
    <label
      className={cn(
        'flex items-start gap-3 px-3 py-2.5',
        disabled ? 'cursor-not-allowed opacity-50' : 'cursor-pointer hover:bg-muted/40',
      )}
    >
      <Checkbox
        className="mt-0.5"
        checked={checked}
        disabled={disabled}
        onCheckedChange={onCheckedChange}
        aria-label={label}
      />
      <Icon className="mt-0.5 h-4 w-4 shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1">
        <span className="flex items-baseline justify-between gap-3">
          <span className="text-[13px] font-medium text-foreground">{label}</span>
          <span className="min-w-0 truncate text-[12px] text-muted-foreground">{subject}</span>
        </span>
        <span className="block text-[12px] text-muted-foreground">{hint}</span>
      </span>
    </label>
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
  const { search, setSearch } = useAdminSearch()
  const threatId = search.threatId ?? ''
  const threat = useQuery(adminThreatQueryOptions(threatId))
  const status = useThreatStatus({ quiet: true })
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
    status.mutate(
      { threatId: t.$id, status: nextStatus },
      { onSuccess: () => nextStatus !== ThreatStatus.Open && go(next) },
    )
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
      <div className="min-h-0 flex-1 space-y-5 overflow-y-auto px-6 pt-2 pb-6">
        <CopyableId id={threatId} size="sm" />
        {threat.isError ? (
          <p className="text-[13px] text-red-600 dark:text-red-400">
            This threat could not be loaded.
          </p>
        ) : !t ? (
          <p className="text-[13px] text-muted-foreground">Loading</p>
        ) : (
          <ThreatDetails threat={t} />
        )}
      </div>
      {t ? (
        <Decisions
          threat={t}
          pending={status.isPending}
          onStatus={setStatus}
          onBlock={() => setBlocking([t])}
        />
      ) : null}
      <BlockAndResolve
        threats={blocking}
        onClose={() => setBlocking([])}
        onDone={() => go(next)}
      />
    </BaseDrawer>
  )
}

/**
 * The decision on a threat, kept in reach at the foot of the panel while the
 * details scroll: each choice with what it means and its key. The threat's
 * status shows as the picked choice; picking it again reopens the threat.
 * Block stays neutral: its dialog confirms in red.
 */
function Decisions({
  threat,
  pending,
  onStatus,
  onBlock,
}: {
  threat: Models.Threat
  pending: boolean
  onStatus: (status: ThreatStatus) => void
  onBlock: () => void
}) {
  const resolved = threat.status === ThreatStatus.Resolved
  const dismissed = threat.status === ThreatStatus.Dismissed
  return (
    <div
      role="group"
      aria-label="Decision"
      className="grid shrink-0 grid-cols-3 gap-2 border-t border-border bg-background px-6 py-4"
    >
      <Decision
        icon={Check}
        tone="text-emerald-600 dark:text-emerald-400"
        label={resolved ? 'Resolved' : 'Resolve'}
        caption={resolved ? 'Click to reopen' : 'Handled'}
        shortcut={resolved ? undefined : 'R'}
        pressed={resolved}
        disabled={pending}
        onClick={() => onStatus(resolved ? ThreatStatus.Open : ThreatStatus.Resolved)}
      />
      <Decision
        icon={X}
        tone="text-muted-foreground"
        label={dismissed ? 'Dismissed' : 'Dismiss'}
        caption={dismissed ? 'Click to reopen' : 'False alarm'}
        shortcut={dismissed ? undefined : 'D'}
        pressed={dismissed}
        disabled={pending}
        onClick={() => onStatus(dismissed ? ThreatStatus.Open : ThreatStatus.Dismissed)}
      />
      <Decision
        icon={ShieldBan}
        tone="text-red-600 dark:text-red-400"
        label="Block"
        caption="And resolve it"
        shortcut="B"
        disabled={pending}
        onClick={onBlock}
      />
    </div>
  )
}

/** One choice: a neutral tile with a colored glyph, its meaning and its key. */
function Decision({
  icon: Icon,
  tone,
  label,
  caption,
  shortcut,
  pressed,
  disabled,
  onClick,
}: {
  icon: LucideIcon
  tone: string
  label: string
  caption: string
  shortcut?: string
  pressed?: boolean
  disabled: boolean
  onClick: () => void
}) {
  const captionId = useId()
  return (
    <button
      type="button"
      aria-label={label}
      aria-describedby={captionId}
      aria-pressed={pressed}
      aria-keyshortcuts={shortcut}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        'flex min-w-0 cursor-pointer flex-col gap-2.5 rounded-lg border p-3 text-start transition-colors outline-none',
        'focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:cursor-not-allowed disabled:opacity-50',
        pressed
          ? 'border-foreground/30 bg-muted'
          : 'border-border bg-muted/30 hover:bg-muted/70',
      )}
    >
      <span className="flex items-center justify-between gap-2">
        <span className="flex h-7 w-7 items-center justify-center rounded-md border border-border bg-background">
          <Icon className={cn('h-4 w-4', tone)} />
        </span>
        {shortcut ? (
          <kbd className="rounded border border-border px-1.5 font-mono text-[10px] leading-4 text-muted-foreground">
            {shortcut}
          </kbd>
        ) : null}
      </span>
      <span className="min-w-0">
        <span className="block truncate text-[13px] font-medium text-foreground">{label}</span>
        <span id={captionId} className="block truncate text-[12px] text-muted-foreground">
          {caption}
        </span>
      </span>
    </button>
  )
}

function ThreatDetails({ threat: t }: { threat: Models.Threat }) {
  const names = useAdminNames({
    organizations: [t.teamId],
    users: [t.userId],
    projects: [{ organizationId: t.teamId, projectId: t.projectId }],
  })
  return (
    <>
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
                  blocked: names.blocked.project(t.projectId),
                }}
              />
            ),
          },
          {
            label: 'Organization',
            value: (
              <EntityLink
                entity={{
                  kind: 'organization',
                  id: t.teamId,
                  name: names.organization(t.teamId),
                  blocked: names.blocked.organization(t.teamId),
                }}
              />
            ),
          },
          {
            label: 'Plan',
            value: names.organizationPlan(t.teamId) ? (
              <PlanBadge plan={names.organizationPlan(t.teamId)} />
            ) : null,
          },
          {
            label: 'Owner',
            value: t.userId ? (
              <EntityLink
                entity={{
                  kind: 'user',
                  id: t.userId,
                  name: names.user(t.userId),
                  blocked: names.blocked.user(t.userId),
                }}
              />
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
