import { useState } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { AppwriteException, BlockMode, BlockResourceType, Query, type Models } from '@appwrite.io/console'
import { TriangleAlert } from 'lucide-react'
import { toast } from 'sonner'
import { DateTimePicker } from '@/components/global/shared/DateTimePicker'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Checkbox } from '@/components/ui/checkbox'
import { Textarea } from '@/components/ui/textarea'
import { sdk } from '@/lib/appwrite/sdk'
import { isReadOnlyBlock } from '@/lib/admin/blocks'
import { BLOCK_MODES, BLOCK_RESOURCE_TYPES, isOneOf } from '@/lib/admin/labels'
import type { AdminSearch } from '@/lib/admin/search'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import {
  updateConsoleUserStatus,
  updateOrganizationStatus,
  useUpdateUserStatus,
} from '@/lib/react-query/hooks/manager'
import { EntitySelector, ResourceSelector } from '../_components/Selectors'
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

/** IDs from a comma-separated URL field, such as `?projects=<id>,<id>`. */
function idList(value: string | undefined) {
  return [...new Set((value ?? '').split(',').map((id) => id.trim()).filter(Boolean))]
}

function count(n: number, word: string) {
  return `${n} ${word}${n === 1 ? '' : 's'}`
}

/**
 * Block or unblock an organization: Manager `PATCH /v1/manager/organizations/status`.
 * A block link can name the organization's projects and Console accounts too
 * (`?projects=<id>,<id>&users=<id>`): all are picked, and one confirm blocks
 * the projects, then the organization, then the accounts.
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
  const projects = status ? [] : idList(search.projects)
  const users = status ? [] : idList(search.users)
  const [spared, setSpared] = useState<Set<string>>(new Set())
  const pickedProjects = projects.filter((id) => !spared.has(`project:${id}`))
  const pickedUsers = users.filter((id) => !spared.has(`user:${id}`))
  const extras = projects.length + users.length > 0
  const mutation = useMutation({
    mutationFn: async () => {
      // Projects stop serving first, then the organization, then its accounts.
      for (const projectId of pickedProjects) {
        await sdk
          .forAdmin()
          .createBlock({ projectId, resourceType: BlockResourceType.Projects, reason: reason.trim() || undefined })
          .catch((error: unknown) => {
            // A project blocked already counts as blocked.
            if (!(error instanceof AppwriteException && error.code === 409)) throw error
          })
      }
      await updateOrganizationStatus({ teamId, status, reason })
      for (const userId of pickedUsers) {
        await updateConsoleUserStatus({ userId, status: false, reason })
      }
    },
    onSuccess: async () => {
      const parts = [
        'the organization',
        ...(pickedProjects.length ? [count(pickedProjects.length, 'project')] : []),
        ...(pickedUsers.length ? [count(pickedUsers.length, 'account')] : []),
      ]
      const last = parts.pop()
      toast.success(
        status
          ? 'Organization unblocked'
          : parts.length
            ? `Blocked ${parts.join(', ')} and ${last}`
            : 'Organization blocked',
      )
      await refresh()
      onClose()
    },
    onError: async (error) => {
      toastActionError(error)
      // What was blocked before the failure stays blocked.
      await refresh()
    },
  })
  const spare = (key: string, picked: boolean) =>
    setSpared((prev) => {
      const next = new Set(prev)
      if (picked) next.delete(key)
      else next.add(key)
      return next
    })
  const rows = [
    ...projects.map((id) => ({ key: `project:${id}`, label: 'Project', id })),
    ...users.map((id) => ({ key: `user:${id}`, label: 'Account', id })),
  ]

  return (
    <ActionDialog
      title={status ? 'Unblock organization' : 'Block organization'}
      description={
        status
          ? 'The organization is reinstated and its projects accept writes again.'
          : extras
            ? 'The organization becomes read-only, and the projects and accounts you pick are blocked with it. Draft organizations cannot be blocked.'
            : 'The organization becomes read-only until it is unblocked. Draft organizations cannot be blocked.'
      }
      confirmLabel={status ? 'Unblock' : pickedProjects.length + pickedUsers.length > 0 ? 'Block all' : 'Block'}
      destructive={!status}
      pending={mutation.isPending}
      disabled={!teamId}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: status ? 'unblock' : 'block', reason }}
    >
      <Subject label="Organization">{teamId}</Subject>
      {rows.length > 0 ? (
        <div className="max-h-64 space-y-1 overflow-y-auto overscroll-auto">
          {rows.map((row) => (
            <label
              key={row.key}
              className="flex cursor-pointer items-center gap-3 rounded-md px-2 py-2 hover:bg-accent/50"
            >
              <Checkbox
                aria-label={`${row.label} ${row.id}`}
                checked={!spared.has(row.key)}
                onCheckedChange={(checked) => spare(row.key, checked === true)}
              />
              <span className="min-w-0 text-[13px]">
                <span className="font-medium text-foreground">{row.label}</span>
                <span className="ms-1.5 font-mono text-[12px] text-muted-foreground">{row.id}</span>
              </span>
            </label>
          ))}
        </div>
      ) : null}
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
