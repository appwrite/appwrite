import { useState } from 'react'
import { useMutation } from '@tanstack/react-query'
import {
  PlatformResourceType,
  ProjectResourceType,
} from '@appwrite.io/console'
import { toast } from 'sonner'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { sdk } from '@/lib/appwrite/sdk'
import {
  isOneOf,
  PLATFORM_RESOURCE_TYPES,
  PROJECT_RESOURCE_TYPES,
} from '@/lib/admin/labels'
import type { AdminEntityKind } from '@/lib/admin/entities'
import type { AdminSearch } from '@/lib/admin/search'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import {
  ActionDialog,
  Field,
  OptionSelect,
  Subject,
  toastActionError,
} from './ActionDialog'
import type { ActionTarget } from './BlockActions'
import { EntitySelector, ResourceSelector } from '../_components/Selectors'
import { UserPicker, useUserPicker } from './UserPicker'

/** Platform resource types that are Admin entities, picked by name. */
const PLATFORM_ENTITY_KINDS: Partial<Record<PlatformResourceType, AdminEntityKind>> = {
  [PlatformResourceType.Users]: 'user',
  [PlatformResourceType.Organizations]: 'organization',
  [PlatformResourceType.Projects]: 'project',
}

type ActionProps = {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}

const CACHE_SCOPES = [
  { value: 'project', label: 'A project (everything it caches)' },
  { value: 'project-resource', label: 'A project resource type or resource' },
  { value: 'platform-resource', label: 'A platform resource type or resource' },
  { value: 'platform', label: 'The whole platform cache' },
] as const

type CacheScope = (typeof CACHE_SCOPES)[number]['value']

function defaultScope(target: ActionTarget): CacheScope {
  if (target.projectId) return 'project'
  if (target.userId || target.organizationId) return 'platform-resource'
  return 'project'
}

/** Purge caches: `DELETE /v1/admin/cache/{platform,project}[/resources]`. */
export function CacheAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const [scope, setScope] = useState<CacheScope>(
    isOneOf(search.value, CACHE_SCOPES) ? search.value : defaultScope(target),
  )
  const [projectId, setProjectId] = useState(target.projectId ?? search.projectId ?? '')
  const [projectOrganization, setProjectOrganization] = useState(target.organizationId)
  const [projectType, setProjectType] = useState<ProjectResourceType>(
    isOneOf(search.resourceType, PROJECT_RESOURCE_TYPES)
      ? search.resourceType
      : ProjectResourceType.Functions,
  )
  const [platformType, setPlatformType] = useState<PlatformResourceType>(
    isOneOf(search.resourceType, PLATFORM_RESOURCE_TYPES)
      ? search.resourceType
      : target.userId
        ? PlatformResourceType.Users
        : target.organizationId
          ? PlatformResourceType.Organizations
          : PlatformResourceType.Projects,
  )
  const [resourceId, setResourceId] = useState(
    search.resourceId ?? target.userId ?? (target.projectId ? '' : target.organizationId) ?? '',
  )
  const needsProject = scope === 'project' || scope === 'project-resource'
  const resourceType = scope === 'project-resource' ? projectType : platformType

  const mutation = useMutation({
    mutationFn: async () => {
      const admin = sdk.forAdmin()
      const id = resourceId.trim() || undefined
      if (scope === 'platform') return admin.deletePlatformCache()
      if (scope === 'platform-resource') {
        return admin.deletePlatformResourceCache({ resourceType: platformType, resourceId: id })
      }
      if (scope === 'project') return admin.deleteProjectCache({ projectId: projectId.trim() })
      return admin.deleteProjectResourceCache({
        projectId: projectId.trim(),
        resourceType: projectType,
        resourceId: id,
      })
    },
    onSuccess: async () => {
      toast.success('Cache purged')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Purge cache"
      description={
        scope === 'platform'
          ? 'Every cached platform record is dropped and rebuilt on the next request in every region. Expect a short load spike.'
          : 'Cached copies are dropped and rebuilt from the database on the next request.'
      }
      confirmLabel="Purge"
      destructive={scope === 'platform'}
      pending={mutation.isPending}
      disabled={needsProject && !projectId.trim()}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'cache',
        value: scope,
        projectId: !needsProject ? undefined : target.projectId ? search.projectId : projectId,
        resourceType: scope === 'platform' || scope === 'project' ? undefined : resourceType,
        resourceId: scope === 'platform' || scope === 'project' ? undefined : resourceId,
      }}
    >
      <Field label="What to purge" htmlFor="cache-scope">
        <OptionSelect id="cache-scope" value={scope} onChange={setScope} options={CACHE_SCOPES} />
      </Field>
      {needsProject ? (
        target.projectId ? (
          <Subject label="Project">{target.projectId}</Subject>
        ) : (
          <Field label="Project" htmlFor="cache-project">
            <EntitySelector
              id="cache-project"
              kind="project"
              value={projectId.trim() || undefined}
              onChange={(entity) => {
                setProjectId(entity?.id ?? '')
                setProjectOrganization(entity?.organizationId)
              }}
            />
          </Field>
        )
      ) : null}
      {scope === 'project-resource' ? (
        <Field label="Resource type" htmlFor="cache-project-type">
          <OptionSelect
            id="cache-project-type"
            value={projectType}
            onChange={setProjectType}
            options={PROJECT_RESOURCE_TYPES}
          />
        </Field>
      ) : null}
      {scope === 'platform-resource' ? (
        <Field label="Resource type" htmlFor="cache-platform-type">
          <OptionSelect
            id="cache-platform-type"
            value={platformType}
            onChange={setPlatformType}
            options={PLATFORM_RESOURCE_TYPES}
          />
        </Field>
      ) : null}
      {scope === 'project-resource' || scope === 'platform-resource' ? (
        <Field
          label="Resource"
          htmlFor="cache-resource"
          hint="Leave empty to purge every resource of this type."
        >
          {scope === 'project-resource' ? (
            <ResourceSelector
              id="cache-resource"
              projectId={projectId.trim()}
              organizationId={projectOrganization}
              type={projectType}
              value={resourceId.trim() || undefined}
              onChange={(id) => setResourceId(id ?? '')}
              emptyLabel="Every resource of this type"
            />
          ) : PLATFORM_ENTITY_KINDS[platformType] ? (
            <EntitySelector
              id="cache-resource"
              kind={PLATFORM_ENTITY_KINDS[platformType]!}
              value={resourceId.trim() || undefined}
              onChange={(entity) => setResourceId(entity?.id ?? '')}
              emptyLabel="Every resource of this type"
            />
          ) : (
            <Input
              id="cache-resource"
              value={resourceId}
              onChange={(e) => setResourceId(e.target.value)}
              className="h-9 font-mono text-[13px]"
            />
          )}
        </Field>
      ) : null}
    </ActionDialog>
  )
}

/** Recalculate usage: `POST /v1/admin/{organizations,projects}/:id/aggregations`. */
export function AggregateAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const isProject = !!target.projectId
  const id = target.projectId ?? target.organizationId ?? ''

  const mutation = useMutation({
    mutationFn: () =>
      isProject
        ? sdk.forAdmin().createProjectAggregation({ projectId: id })
        : sdk.forAdmin().createOrganizationAggregation({ organizationId: id }),
    onSuccess: async () => {
      toast.success('Usage recalculation started')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Recalculate usage"
      description={
        isProject
          ? "Recounts the project's usage for the current billing period. Environments cannot be recalculated on their own."
          : "Recounts the organization's current billing cycle in the background: its usage, pending invoice and crossed limits. It uses the project usage already recorded, so recalculate a project first for its latest usage."
      }
      confirmLabel="Recalculate"
      pending={mutation.isPending}
      disabled={!id}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: 'aggregate' }}
    >
      <Subject label={isProject ? 'Project' : 'Organization'}>{id || '—'}</Subject>
    </ActionDialog>
  )
}

const ROLE_COPY = {
  admin: {
    title: 'Admin access',
    grant: 'Lets the user call the Admin API: organizations, billing, threats, blocks and caches.',
    revoke: 'The user can no longer call the Admin API.',
  },
  impersonator: {
    title: 'Impersonation access',
    grant: 'Lets the user browse console users and act as any of them in the Console. Actions are logged as theirs.',
    revoke: 'The user can no longer impersonate console users.',
  },
} as const

/** Grant or revoke a staff flag: `PATCH /v1/admin/users/:id/{admin,impersonator}`. */
export function RoleAction({
  search,
  target,
  onClose,
  role,
}: ActionProps & { role: 'admin' | 'impersonator' }) {
  const refresh = useAdminRefresh()
  const grant = search.value !== 'false'
  const userId = target.userId ?? ''
  const copy = ROLE_COPY[role]

  const mutation = useMutation({
    mutationFn: () =>
      role === 'admin'
        ? sdk.forAdmin().updateUserAdmin({ userId, admin: grant })
        : sdk.forAdmin().updateUserImpersonator({ userId, impersonator: grant }),
    onSuccess: async () => {
      toast.success(`${copy.title} ${grant ? 'granted' : 'revoked'}`)
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={`${grant ? 'Grant' : 'Revoke'} ${copy.title.toLowerCase()}`}
      description={grant ? copy.grant : copy.revoke}
      confirmLabel={grant ? 'Grant' : 'Revoke'}
      destructive={!grant}
      pending={mutation.isPending}
      disabled={!userId}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{ ...search, action: role, value: String(grant) }}
    >
      <Subject label="User">{userId || '—'}</Subject>
    </ActionDialog>
  )
}

const STAFF_ROLES = ['impersonator', 'admin'] as const
type StaffRole = (typeof STAFF_ROLES)[number]

const STAFF_ROLE_COPY: Record<StaffRole, { label: string; description: string }> = {
  impersonator: {
    label: 'Impersonation',
    description: 'Opens Admin, browses console users and acts as any of them.',
  },
  admin: {
    label: 'Admin API',
    description: 'Organizations, billing, threats, blocks and caches.',
  },
}

/**
 * Add staff: find a console user, then grant the flags picked. Opens from
 * `?action=staff&userId=<id>&value=impersonator,admin`.
 */
export function StaffAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const picker = useUserPicker(target.userId ?? '')
  const { user, term } = picker
  const requested = (search.value ?? 'impersonator').split(',')
  const [roles, setRoles] = useState<Set<StaffRole>>(
    () => new Set(STAFF_ROLES.filter((role) => requested.includes(role))),
  )

  const mutation = useMutation({
    mutationFn: async () => {
      if (!user) return
      const admin = sdk.forAdmin()
      if (roles.has('impersonator')) {
        await admin.updateUserImpersonator({ userId: user.$id, impersonator: true })
      }
      if (roles.has('admin')) {
        await admin.updateUserAdmin({ userId: user.$id, admin: true })
      }
    },
    onSuccess: async () => {
      toast.success(`${user?.name || user?.email || 'User'} added to staff`)
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  const toggle = (role: StaffRole, on: boolean) =>
    setRoles((current) => {
      const next = new Set(current)
      if (on) next.add(role)
      else next.delete(role)
      return next
    })

  return (
    <ActionDialog
      title="Add staff"
      description="Gives a console user access to Admin. Every action they take is logged as theirs."
      confirmLabel="Add to staff"
      pending={mutation.isPending}
      disabled={!user || roles.size === 0}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'staff',
        userId: user?.$id ?? (term.trim() || undefined),
        value: [...roles].join(',') || undefined,
      }}
    >
      <UserPicker picker={picker} id="staff-user" />
      <fieldset className="space-y-2">
        <legend className="mb-2 text-[13px] font-medium text-foreground">Access</legend>
        {STAFF_ROLES.map((role) => (
          <label
            key={role}
            htmlFor={`staff-${role}`}
            className="flex cursor-pointer items-start gap-3 rounded-lg border border-border px-3 py-2.5 hover:bg-accent/40"
          >
            <Checkbox
              id={`staff-${role}`}
              checked={roles.has(role)}
              onCheckedChange={(checked) => toggle(role, checked === true)}
              className="mt-0.5"
            />
            <span className="min-w-0">
              <span className="block text-[13px] font-medium text-foreground">
                {STAFF_ROLE_COPY[role].label}
              </span>
              <span className="block text-[12px] text-muted-foreground">
                {STAFF_ROLE_COPY[role].description}
              </span>
            </span>
          </label>
        ))}
      </fieldset>
    </ActionDialog>
  )
}
