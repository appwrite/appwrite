import { useState, type ReactNode } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { AppwriteException, BlockMode, BlockResourceType, Query, type Models } from '@appwrite.io/console'
import { Boxes, Building2, Check, TriangleAlert, UserRound, type LucideIcon } from 'lucide-react'
import { toast } from 'sonner'
import { DateTimePicker } from '@/components/global/shared/DateTimePicker'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Checkbox } from '@/components/ui/checkbox'
import { Textarea } from '@/components/ui/textarea'
import { sdk } from '@/lib/appwrite/sdk'
import {
  isReadOnlyBlock,
  organizationBlockState,
  projectBlockState,
  userBlockState,
} from '@/lib/admin/blocks'
import { BLOCK_MODES, BLOCK_RESOURCE_TYPES, isOneOf } from '@/lib/admin/labels'
import type { AdminSearch } from '@/lib/admin/search'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  adminOrganizationNamesQueryOptions,
  adminProjectsByIdQueryOptions,
  adminUserNamesQueryOptions,
  useAdminRefresh,
} from '@/lib/react-query/hooks/admin'
import {
  updateConsoleUserStatus,
  updateOrganizationStatus,
  useUpdateUserStatus,
} from '@/lib/react-query/hooks/manager'
import { getBillingPlanDisplayLabel, isPayingTier } from '@/lib/utils/plan-filter'
import { adminErrorMessage } from '../_components/AdminTable'
import { BlockedBadge, PlanBadge, When } from '../_components/Cells'
import { EntitySelector, ResourceSelector } from '../_components/Selectors'
import { PayingCustomers } from '../_components/ThreatsTable'
import { useAdminSearch } from '../_components/use-admin-search'
import {
  ActionDialog,
  Field,
  OptionSelect,
  Subject,
  toastActionError,
} from './ActionDialog'

export type ActionTarget = {
  userId?: string
  organizationId?: string
  projectId?: string
}

type ActionProps = {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}

/** Block a project or resources in it: `POST /v1/admin/blocks`. */
export function ResourceBlockAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const [projectId, setProjectId] = useState(target.projectId ?? search.projectId ?? '')
  const [projectOrganization, setProjectOrganization] = useState(target.organizationId)
  const [resourceType, setResourceType] = useState<BlockResourceType>(
    isOneOf(search.resourceType, BLOCK_RESOURCE_TYPES)
      ? search.resourceType
      : BlockResourceType.Projects,
  )
  const [resourceId, setResourceId] = useState(search.resourceId ?? '')
  const [mode, setMode] = useState<BlockMode>(
    isOneOf(search.mode, BLOCK_MODES) ? search.mode : BlockMode.Full,
  )
  const [reason, setReason] = useState(search.reason ?? '')
  const [expiredAt, setExpiredAt] = useState<string | null>(search.expiredAt ?? null)
  const isProject = resourceType === BlockResourceType.Projects
  const canReadOnly = resourceType === BlockResourceType.Databases
  const { openAction } = useAdminSearch()

  // Cloud keeps one block per project, type and resource ID, expired or not.
  const lookupId = useDebouncedValue(projectId.trim(), 300)
  const blocks = useQuery({
    queryKey: ['admin', 'blocks', 'existing', lookupId],
    queryFn: () =>
      sdk.forAdmin().listBlocks({
        queries: [Query.equal('projectId', [lookupId]), Query.limit(100)],
      }),
    enabled: !!lookupId,
  })
  const existing =
    lookupId === projectId.trim()
      ? blocks.data?.blocks.find(
          (block) =>
            block.resourceType === resourceType &&
            (block.resourceId || '') === (isProject ? '' : resourceId.trim()),
        )
      : undefined

  const mutation = useMutation({
    mutationFn: () =>
      sdk.forAdmin().createBlock({
        projectId: projectId.trim(),
        resourceType,
        resourceId: isProject ? undefined : resourceId.trim() || undefined,
        mode: canReadOnly ? mode : undefined,
        reason: reason.trim() || undefined,
        expiredAt: expiredAt || undefined,
      }),
    onSuccess: async () => {
      toast.success(isProject ? 'Project blocked' : 'Block created')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={isProject ? 'Block project' : 'Block resources'}
      description={
        isProject
          ? 'Every request to the project is refused until the block is removed or expires.'
          : resourceId.trim()
            ? 'Requests to this resource are refused until the block is removed or expires.'
            : 'With no resource ID, every resource of this type in the project is blocked.'
      }
      confirmLabel="Block"
      destructive
      pending={mutation.isPending}
      disabled={!projectId.trim() || !!existing}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'block',
        projectId: target.projectId ? search.projectId : projectId,
        resourceType,
        resourceId: isProject ? undefined : resourceId,
        mode: canReadOnly ? mode : undefined,
        reason,
        expiredAt: expiredAt ?? undefined,
      }}
    >
      {target.projectId ? (
        <Subject label="Project">{target.projectId}</Subject>
      ) : (
        <Field label="Project" htmlFor="block-project">
          <EntitySelector
            id="block-project"
            kind="project"
            value={projectId.trim() || undefined}
            onChange={(entity) => {
              setProjectId(entity?.id ?? '')
              setProjectOrganization(entity?.organizationId)
            }}
          />
        </Field>
      )}
      {existing ? (
        <ExistingBlock
          block={existing}
          onRemove={() =>
            openAction('unblock', {
              projectId: target.projectId ? search.projectId : projectId.trim(),
              resourceType,
              resourceId: existing.resourceId || undefined,
            })
          }
        />
      ) : null}
      <Field label="What to block" htmlFor="block-type">
        <OptionSelect
          id="block-type"
          value={resourceType}
          onChange={setResourceType}
          options={BLOCK_RESOURCE_TYPES}
        />
      </Field>
      {isProject ? null : (
        <Field
          label="Resource"
          htmlFor="block-resource"
          hint="Leave empty to block every resource of this type."
        >
          <ResourceSelector
            id="block-resource"
            projectId={projectId.trim()}
            organizationId={projectOrganization}
            type={resourceType}
            value={resourceId.trim() || undefined}
            onChange={(id) => setResourceId(id ?? '')}
            emptyLabel="Every resource of this type"
          />
        </Field>
      )}
      {canReadOnly ? (
        <Field label="Mode" htmlFor="block-mode">
          <OptionSelect id="block-mode" value={mode} onChange={setMode} options={BLOCK_MODES} />
        </Field>
      ) : null}
      <Field label="Reason" htmlFor="block-reason" hint="For operators. The project's owners see the block, not the reason.">
        <Textarea
          id="block-reason"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={2}
          className="text-[13px]"
        />
      </Field>
      <Field label="Expires" hint="Optional. Leave empty to block until removed.">
        <DateTimePicker
          value={expiredAt}
          onChange={setExpiredAt}
          min={new Date()}
          clearable
          placeholder="Never"
        />
      </Field>
    </ActionDialog>
  )
}

/** The block already on what the form names: Cloud refuses a second one. */
function ExistingBlock({
  block,
  onRemove,
}: {
  block: Models.AdminBlock
  onRemove: () => void
}) {
  const kind = block.resourceType.endsWith('s')
    ? block.resourceType.slice(0, -1)
    : block.resourceType
  const expired = !!block.expiredAt && new Date(block.expiredAt).getTime() <= Date.now()
  return (
    <Alert className="border-amber-500/30 bg-transparent">
      <TriangleAlert className="text-amber-600 dark:text-amber-400" />
      <AlertTitle className="text-[13px] font-medium text-amber-700 dark:text-amber-400">
        {block.resourceType === BlockResourceType.Projects
          ? 'This project is already blocked'
          : block.resourceId
            ? `This ${kind} is already blocked`
            : `Every ${kind} in this project is already blocked`}
      </AlertTitle>
      <AlertDescription className="text-[12px] leading-snug text-muted-foreground">
        <p>
          {isReadOnlyBlock(block) ? 'Read-only' : 'Full'} block placed{' '}
          <DateTooltip date={block.$createdAt} showFormattedDate />
          {block.expiredAt ? (
            <>
              , {expired ? 'expired' : 'expires'}{' '}
              <DateTooltip date={block.expiredAt} showFormattedDate />
            </>
          ) : (
            ', no expiry'
          )}
          .
        </p>
        {block.reason ? (
          <p className="line-clamp-2" title={block.reason}>
            {block.reason}
          </p>
        ) : null}
        <p>
          Remove it to place a new one.{' '}
          <button
            type="button"
            onClick={onRemove}
            className="font-medium text-foreground underline underline-offset-2 hover:no-underline"
          >
            Remove block
          </button>
        </p>
      </AlertDescription>
    </Alert>
  )
}

/** Remove a project's blocks: `DELETE /v1/admin/blocks/:blockId` for each. */
export function ResourceUnblockAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const projectId = target.projectId ?? search.projectId ?? ''
  const blocks = useQuery({
    queryKey: ['admin', 'blocks', 'unblock', projectId, search.resourceType, search.resourceId],
    queryFn: () =>
      sdk.forAdmin().listBlocks({
        queries: [
          Query.equal('projectId', [projectId]),
          ...(search.resourceType ? [Query.equal('resourceType', [search.resourceType])] : []),
          ...(search.resourceId ? [Query.equal('resourceId', [search.resourceId])] : []),
          Query.limit(100),
        ],
      }),
    enabled: !!projectId,
  })
  const list = blocks.data?.blocks ?? []
  const [unchecked, setUnchecked] = useState<Set<string>>(new Set())
  const selected = list.filter((block) => !unchecked.has(block.$id))

  const mutation = useMutation({
    mutationFn: async () => {
      for (const block of selected) {
        await sdk.forAdmin().deleteBlock({ blockId: block.$id })
      }
    },
    onSuccess: async () => {
      toast.success(selected.length === 1 ? 'Block removed' : `${selected.length} blocks removed`)
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Remove blocks"
      description="Requests to these resources are served again once their blocks are removed."
      confirmLabel={selected.length > 1 ? `Remove ${selected.length} blocks` : 'Remove block'}
      pending={mutation.isPending}
      disabled={selected.length === 0}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: 'unblock' }}
    >
      <Subject label="Project">{projectId || '—'}</Subject>
      {blocks.isPending ? (
        <p className="text-[13px] text-muted-foreground">Loading blocks</p>
      ) : list.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">
          Nothing matching is blocked in this project.
        </p>
      ) : (
        <div className="max-h-64 space-y-1 overflow-y-auto overscroll-auto">
          {list.map((block) => (
            <label
              key={block.$id}
              className="flex cursor-pointer items-start gap-3 rounded-md px-2 py-2 hover:bg-accent/50"
            >
              <Checkbox
                checked={!unchecked.has(block.$id)}
                onCheckedChange={(checked) =>
                  setUnchecked((prev) => {
                    const next = new Set(prev)
                    if (checked) next.delete(block.$id)
                    else next.add(block.$id)
                    return next
                  })
                }
                className="mt-0.5"
              />
              <span className="min-w-0 text-[13px]">
                <span className="block font-medium capitalize text-foreground">
                  {block.resourceType}
                  {block.resourceId ? (
                    <span className="ms-1.5 font-mono text-[12px] font-normal normal-case text-muted-foreground">
                      {block.resourceId}
                    </span>
                  ) : null}
                </span>
                <span className="block truncate text-[12px] text-muted-foreground">
                  {block.mode}
                  {block.reason ? ` · ${block.reason}` : ''}
                </span>
              </span>
            </label>
          ))}
        </div>
      )}
    </ActionDialog>
  )
}

/** Block or unblock a console user: Manager `PATCH /v1/manager/users/status`. */
export function UserStatusAction({
  search,
  target,
  onClose,
  status,
}: ActionProps & { status: boolean }) {
  const refresh = useAdminRefresh()
  const [userId, setUserId] = useState(target.userId ?? '')
  const [reason, setReason] = useState(search.reason ?? '')
  const mutation = useUpdateUserStatus({
    onSuccess: async () => {
      toast.success(status ? 'User unblocked' : 'User blocked')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={status ? 'Unblock user' : 'Block user'}
      description={
        status
          ? 'The user can sign in to the Console again.'
          : 'Every Console request the user makes is refused, and they cannot sign in, until they are unblocked.'
      }
      confirmLabel={status ? 'Unblock' : 'Block'}
      destructive={!status}
      pending={mutation.isPending}
      disabled={!userId.trim()}
      onConfirm={() => mutation.mutate({ status, userId, reason })}
      onClose={onClose}
      share={{ ...search, action: status ? 'unblock' : 'block', reason }}
    >
      {target.userId ? (
        <Subject label="User">{target.userId}</Subject>
      ) : (
        <Field label="User" htmlFor="user-status-id">
          <EntitySelector
            id="user-status-id"
            kind="user"
            value={userId.trim() || undefined}
            onChange={(entity) => setUserId(entity?.id ?? '')}
          />
        </Field>
      )}
      <Field label="Reason" htmlFor="user-status-reason">
        <Textarea
          id="user-status-reason"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={2}
          className="text-[13px]"
        />
      </Field>
    </ActionDialog>
  )
}

/**
 * Block or unblock an organization: Manager `PATCH /v1/manager/organizations/status`.
 * To block its projects and accounts with it, link to Block all instead.
 */
export function OrganizationStatusAction({
  search,
  target,
  onClose,
  status,
}: ActionProps & { status: boolean }) {
  const refresh = useAdminRefresh()
  const [reason, setReason] = useState(search.reason ?? '')
  const teamId = target.organizationId ?? ''
  const mutation = useMutation({
    mutationFn: () => updateOrganizationStatus({ teamId, status, reason }),
    onSuccess: async () => {
      toast.success(status ? 'Organization unblocked' : 'Organization blocked')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={status ? 'Unblock organization' : 'Block organization'}
      description={
        status
          ? 'The organization is reinstated and its projects accept writes again.'
          : 'The organization becomes read-only until it is unblocked. Draft organizations cannot be blocked.'
      }
      confirmLabel={status ? 'Unblock' : 'Block'}
      destructive={!status}
      pending={mutation.isPending}
      disabled={!teamId}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: status ? 'unblock' : 'block', reason }}
    >
      <Subject label="Organization">{teamId}</Subject>
      <Field label="Reason" htmlFor="org-status-reason">
        <Textarea
          id="org-status-reason"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={2}
          className="text-[13px]"
        />
      </Field>
    </ActionDialog>
  )
}

/** IDs from a comma-separated URL field, such as `?projects=<id>,<id>`. */
export function idList(...values: (string | undefined)[]) {
  return [
    ...new Set(
      values
        .flatMap((value) => (value ?? '').split(','))
        .map((id) => id.trim())
        .filter(Boolean),
    ),
  ]
}

/** Whether a block link names more than the page's own entity. */
export function namesBlockList(search: AdminSearch) {
  return !!(search.organizations || search.projects || search.users)
}

type BlockKind = 'project' | 'organization' | 'account'

type BlockStep = { key: string; kind: BlockKind; id: string }

const BLOCK_KIND_LABELS: Record<BlockKind, string> = {
  project: 'Project',
  organization: 'Organization',
  account: 'Account',
}

function count(n: number, word: string) {
  return `${n} ${word}${n === 1 ? '' : 's'}`
}

/** "2 organizations, 3 projects and 2 accounts" */
function summary(steps: BlockStep[]) {
  const parts = (['organization', 'project', 'account'] as const)
    .map((kind) => [kind, steps.filter((step) => step.kind === kind).length] as const)
    .filter(([, n]) => n > 0)
    .map(([kind, n]) => count(n, kind))
  const last = parts.pop() ?? 'nothing'
  return parts.length ? `${parts.join(', ')} and ${last}` : last
}

/** One step of Block all. A project blocked already counts as blocked. */
async function blockStep(step: BlockStep, reason: string) {
  if (step.kind === 'project') {
    await sdk
      .forAdmin()
      .createBlock({
        projectId: step.id,
        resourceType: BlockResourceType.Projects,
        reason: reason.trim() || undefined,
      })
      .catch((error: unknown) => {
        if (!(error instanceof AppwriteException && error.code === 409)) throw error
      })
    return
  }
  if (step.kind === 'organization') {
    await updateOrganizationStatus({ teamId: step.id, status: false, reason })
    return
  }
  await updateConsoleUserStatus({ userId: step.id, status: false, reason })
}

/** Shown in this order; blocked projects first, then organizations, then accounts. */
const BLOCK_GROUPS: { kind: BlockKind; label: string; icon: LucideIcon }[] = [
  { kind: 'organization', label: 'Organizations', icon: Building2 },
  { kind: 'project', label: 'Projects', icon: Boxes },
  { kind: 'account', label: 'Accounts', icon: UserRound },
]
const BLOCK_ORDER: BlockKind[] = ['project', 'organization', 'account']

/** What the dialog knows about one ID: enough to tell a mistake before confirming. */
type BlockDetail = {
  name?: string
  badges: ReactNode[]
  facts: ReactNode[]
  /** Something to check before blocking, such as an ID that was not found. */
  warning?: string
  /** Blocked already, so Block all skips it. */
  blocked: boolean
}

/**
 * Block organizations, projects and Console accounts on one confirm, from a
 * link such as `/admin/blocks?action=block&organizations=<id>&projects=<id>,<id>&users=<id>`.
 * The page's own organization, project or user joins the list. Each row shows
 * what the ID is (name, plan, owner, dates, block state) so a wrong ID stands
 * out, and paying organizations are called out above the list. Projects stop
 * serving first, then organizations go read-only, then accounts are blocked.
 * Accounts and projects blocked already are skipped. A step that fails
 * doesn't stop the others; confirming again retries only the failed ones.
 */
export function BlockAllAction({
  search,
  page,
  onClose,
}: {
  search: AdminSearch
  /** The entity of the page the link opened on, if any. */
  page: ActionTarget
  onClose: () => void
}) {
  const refresh = useAdminRefresh()
  const [reason, setReason] = useState(search.reason ?? '')
  const steps: BlockStep[] = [
    ...idList(page.projectId, search.projects).map((id) => ({ kind: 'project' as const, id })),
    ...idList(page.organizationId, search.organizations).map((id) => ({ kind: 'organization' as const, id })),
    ...idList(page.userId, search.users).map((id) => ({ kind: 'account' as const, id })),
  ].map((step) => ({ ...step, key: `${step.kind}:${step.id}` }))
  const ids = (kind: BlockKind) => steps.filter((step) => step.kind === kind).map((step) => step.id)

  const projects = useQuery(adminProjectsByIdQueryOptions(ids('project'), ids('organization')))
  // Organizations named in the link, and those the projects belong to.
  const teams = useQuery(
    adminOrganizationNamesQueryOptions([
      ...ids('organization'),
      ...[...(projects.data?.values() ?? [])].map((project) => project.teamId),
    ]),
  )
  const people = useQuery(adminUserNamesQueryOptions(ids('account')))
  const loading = projects.isLoading || teams.isLoading || people.isLoading

  const detail = (step: BlockStep): BlockDetail => {
    if (step.kind === 'organization') {
      const team = teams.data?.get(step.id)
      if (!team) return { badges: [], facts: [], blocked: false, warning: teams.isFetched ? 'Not found' : undefined }
      return {
        name: team.name,
        badges: [
          <PlanBadge key="plan" plan={team.billingPlan} />,
          <BlockedBadge key="block" state={organizationBlockState(team)} label={team.status === 'readonly' ? 'Read-only' : undefined} />,
        ],
        facts: [
          count(team.total, 'member'),
          <span key="created">
            created <When date={team.$createdAt} />
          </span>,
        ],
        blocked: false,
      }
    }
    if (step.kind === 'project') {
      const project = projects.data?.get(step.id)
      if (!project)
        return {
          badges: [],
          facts: [],
          blocked: false,
          warning: projects.isFetched ? 'Not in these organizations: check the ID before blocking' : undefined,
        }
      const state = projectBlockState(project.blocks)
      return {
        name: project.name,
        badges: [<BlockedBadge key="block" state={state} />],
        facts: [
          teams.data?.get(project.teamId)?.name ?? project.teamId,
          project.region?.toUpperCase(),
          <span key="created">
            created <When date={project.$createdAt} />
          </span>,
          project.pingedAt ? (
            <span key="used">
              last used <When date={project.pingedAt} />
            </span>
          ) : (
            'never used'
          ),
        ],
        blocked: state?.level === 'full',
      }
    }
    const user = people.data?.get(step.id)
    if (!user) return { badges: [], facts: [], blocked: false, warning: people.isFetched ? 'Not found' : undefined }
    const state = userBlockState(user)
    return {
      name: user.name || user.email,
      badges: [<BlockedBadge key="block" state={state} />],
      facts: [
        user.email,
        user.emailVerification ? null : 'unverified',
        <span key="joined">
          joined <When date={user.registration} />
        </span>,
        user.accessedAt ? (
          <span key="seen">
            last seen <When date={user.accessedAt} />
          </span>
        ) : null,
      ],
      blocked: !!state,
    }
  }
  const details = new Map(steps.map((step) => [step.key, detail(step)]))
  const blockedAlready = (step: BlockStep) => details.get(step.key)?.blocked ?? false

  const [spared, setSpared] = useState<Set<string>>(new Set())
  const [done, setDone] = useState<Set<string>>(new Set())
  const [failed, setFailed] = useState<Map<string, string>>(new Map())
  const picked = steps
    .filter((step) => !spared.has(step.key) && !done.has(step.key) && !blockedAlready(step))
    .sort((a, b) => BLOCK_ORDER.indexOf(a.kind) - BLOCK_ORDER.indexOf(b.kind))
  const paying = ids('organization').filter((id) => isPayingTier(teams.data?.get(id)?.billingPlan))

  const mutation = useMutation({
    mutationFn: async () => {
      const attempted = picked
      const errors = new Map<string, string>()
      for (const step of attempted) {
        try {
          await blockStep(step, reason)
          setDone((prev) => new Set(prev).add(step.key))
        } catch (error) {
          errors.set(step.key, adminErrorMessage(error))
        }
      }
      setFailed(errors)
      return { errors, attempted: attempted.length }
    },
    onSuccess: ({ errors, attempted }) => {
      // The result shows at once; pages catch up after. What was blocked
      // stays blocked, even when a step failed.
      void refresh()
      if (errors.size === 0) {
        toast.success(`Blocked ${summary(steps.filter((step) => !spared.has(step.key) && !blockedAlready(step)))}`)
        onClose()
        return
      }
      toast.error(
        `${count(errors.size, 'step')} of ${attempted} failed. The rest are blocked; confirm again to retry.`,
      )
    },
    onError: toastActionError,
  })

  const spare = (key: string, keep: boolean) =>
    setSpared((prev) => {
      const next = new Set(prev)
      if (keep) next.delete(key)
      else next.add(key)
      return next
    })
  // Copy link shares what is still picked, minus the page's own entity.
  const shared = (kind: BlockKind, own?: string) =>
    steps
      .filter((step) => step.kind === kind && step.id !== own && !spared.has(step.key))
      .map((step) => step.id)
      .join(',') || undefined

  return (
    <ActionDialog
      title="Block all"
      description="Check each one before you confirm: projects stop serving, organizations become read-only and accounts cannot sign in to the Console. Untick anything to spare it."
      confirmLabel={failed.size > 0 ? 'Retry' : picked.length > 0 ? `Block ${picked.length}` : 'Block all'}
      destructive
      pending={mutation.isPending}
      disabled={picked.length === 0 || loading}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'block',
        reason,
        projects: shared('project', page.projectId),
        organizations: shared('organization', page.organizationId),
        users: shared('account', page.userId),
      }}
    >
      {paying.length > 0 ? (
        <PayingCustomers
          organizations={paying.map((id) => ({
            name: teams.data?.get(id)?.name ?? id,
            plan: getBillingPlanDisplayLabel(teams.data?.get(id)?.billingPlan),
          }))}
          of={ids('organization').length}
        />
      ) : null}
      <div className="space-y-3">
        {BLOCK_GROUPS.map(({ kind, label, icon: Icon }) => {
          const group = steps.filter((step) => step.kind === kind)
          if (group.length === 0) return null
          return (
            <section key={kind} aria-label={label}>
              <h3 className="mb-1 flex items-center gap-1.5 px-2 text-[12px] font-medium text-muted-foreground">
                <Icon className="h-3.5 w-3.5" />
                {label}
                <span className="tabular-nums">· {group.length}</span>
              </h3>
              <div className="divide-y divide-border overflow-hidden rounded-lg border border-border">
                {group.map((step) => (
                  <BlockAllRow
                    key={step.key}
                    step={step}
                    detail={details.get(step.key)!}
                    loading={loading}
                    checked={!spared.has(step.key)}
                    disabled={done.has(step.key) || blockedAlready(step) || mutation.isPending}
                    done={done.has(step.key)}
                    error={failed.get(step.key)}
                    onCheckedChange={(checked) => spare(step.key, checked)}
                  />
                ))}
              </div>
            </section>
          )
        })}
      </div>
      <Field label="Reason" htmlFor="block-all-reason">
        <Textarea
          id="block-all-reason"
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={2}
          className="text-[13px]"
        />
      </Field>
    </ActionDialog>
  )
}

/** One ID in Block all: its name, what it is, and what happened to it. */
function BlockAllRow({
  step,
  detail,
  loading,
  checked,
  disabled,
  done,
  error,
  onCheckedChange,
}: {
  step: BlockStep
  detail: BlockDetail
  loading: boolean
  checked: boolean
  disabled: boolean
  done: boolean
  error?: string
  onCheckedChange: (checked: boolean) => void
}) {
  const facts = detail.facts.filter((fact) => fact !== null && fact !== undefined && fact !== '')
  return (
    <label className="flex cursor-pointer items-start gap-3 px-3 py-2.5 hover:bg-accent/50">
      <Checkbox
        aria-label={`${BLOCK_KIND_LABELS[step.kind]} ${step.id}`}
        checked={checked}
        disabled={disabled}
        onCheckedChange={(value) => onCheckedChange(value === true)}
        className="mt-0.5"
      />
      <span className="min-w-0 flex-1 text-[13px]">
        <span className="flex items-center gap-1.5">
          <span className="min-w-0 truncate font-medium text-foreground">
            {detail.name ?? <span className="font-mono text-[12px] font-normal">{step.id}</span>}
          </span>
          {detail.badges}
          {done ? (
            <span className="ms-auto flex shrink-0 items-center gap-1 text-[12px] text-muted-foreground">
              <Check className="h-3.5 w-3.5" />
              Blocked
            </span>
          ) : null}
        </span>
        <span className="mt-0.5 block break-words text-[12px] text-muted-foreground">
          {detail.name ? <span className="font-mono">{step.id}</span> : null}
          {facts.map((fact, i) => (
            <span key={i}>
              {detail.name || i > 0 ? ' · ' : ''}
              {fact}
            </span>
          ))}
          {loading && !detail.name ? ' Loading details' : null}
        </span>
        {detail.blocked && !done ? (
          <span className="mt-0.5 block text-[12px] text-muted-foreground">Blocked already: skipped.</span>
        ) : null}
        {detail.warning ? (
          <span className="mt-0.5 block text-[12px] text-amber-700 dark:text-amber-400">{detail.warning}</span>
        ) : null}
        {error ? <span className="mt-0.5 block text-[12px] text-destructive">{error}</span> : null}
      </span>
    </label>
  )
}
