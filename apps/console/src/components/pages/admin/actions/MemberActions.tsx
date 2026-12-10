import { useState } from 'react'
import { useMutation, useQuery } from '@tanstack/react-query'
import { toast } from 'sonner'
import { Checkbox } from '@/components/ui/checkbox'
import { Input } from '@/components/ui/input'
import { adminPreview } from '@/lib/appwrite/admin-preview'
import { ORGANIZATION_ROLES, type OrganizationRole } from '@/lib/admin/labels'
import type { AdminSearch } from '@/lib/admin/search'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  adminOrganizationQueryOptions,
  adminUserQueryOptions,
  useAdminRefresh,
} from '@/lib/react-query/hooks/admin'
import {
  ActionDialog,
  Field,
  ReasonField,
  Subject,
  toastActionError,
} from './ActionDialog'
import type { ActionTarget } from './BlockActions'
import { UserPicker, useUserPicker } from './UserPicker'

type ActionProps = {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}

/** The roles a link names (`?value=owner,billing`), or `fallback`. */
function linkedRoles(value: string | undefined, fallback: OrganizationRole[]) {
  const named = (value ?? '').split(',')
  const roles = ORGANIZATION_ROLES.map((role) => role.value).filter((role) =>
    named.includes(role),
  )
  return new Set<OrganizationRole>(roles.length > 0 ? roles : fallback)
}

/** In the order the roles are listed, for the API and for links. */
function rolesInOrder(roles: Set<OrganizationRole>) {
  return ORGANIZATION_ROLES.map((role) => role.value).filter((role) =>
    roles.has(role),
  )
}

/**
 * Add a console user to an organization:
 * `POST /v1/admin/organizations/:organizationId/memberships`. On an
 * organization page it picks the user (a link names one with `?userId=`); on
 * a user page, the organization.
 */
export function MemberAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const onOrganization = !!target.organizationId
  const [organizationId, setOrganizationId] = useState(
    target.organizationId ?? '',
  )
  const lookupId = useDebouncedValue(organizationId.trim(), 300)
  const organization = useQuery(adminOrganizationQueryOptions(lookupId))
  const picker = useUserPicker(onOrganization ? (target.userId ?? '') : '')
  const user = useQuery(
    adminUserQueryOptions(onOrganization ? '' : (target.userId ?? '')),
  )
  const userId = onOrganization ? picker.user?.$id : target.userId
  const [roles, setRoles] = useState(() =>
    linkedRoles(search.value, ['developer']),
  )
  const [reason, setReason] = useState(search.reason ?? '')

  const mutation = useMutation({
    mutationFn: () =>
      adminPreview.createOrganizationMembership({
        organizationId: organizationId.trim(),
        userId: userId!,
        roles: rolesInOrder(roles),
        reason: reason.trim(),
      }),
    onSuccess: async (membership) => {
      toast.success(
        `${membership.userName || membership.userEmail || 'User'} added to ${membership.teamName || 'the organization'}`,
      )
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title={onOrganization ? 'Add member' : 'Add to organization'}
      description="The user joins at once, with no invitation or email. A pending invitation of theirs is confirmed with these roles instead. The plan's seat limit is not checked."
      confirmLabel={onOrganization ? 'Add member' : 'Add'}
      pending={mutation.isPending}
      disabled={
        !organizationId.trim() || !userId || roles.size === 0 || !reason.trim()
      }
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'member',
        userId: onOrganization
          ? (picker.user?.$id ?? (picker.term.trim() || undefined))
          : undefined,
        value: rolesInOrder(roles).join(',') || undefined,
        reason,
      }}
    >
      {onOrganization ? (
        <>
          <Subject label="Organization">
            {organization.data?.name || target.organizationId}
          </Subject>
          <UserPicker picker={picker} id="member-user" />
        </>
      ) : (
        <>
          <Subject label="User">
            {user.data?.name || user.data?.email || target.userId || '-'}
          </Subject>
          <Field
            label="Organization ID"
            htmlFor="member-organization"
            hint={
              organization.data
                ? organization.data.name || organization.data.$id
                : organization.isError
                  ? 'No organization has this ID.'
                  : undefined
            }
          >
            <Input
              id="member-organization"
              value={organizationId}
              onChange={(e) => setOrganizationId(e.target.value)}
              className="h-9 font-mono text-[13px]"
              autoComplete="off"
              autoFocus
            />
          </Field>
        </>
      )}
      <RoleFields id="member" roles={roles} onChange={setRoles} />
      <ReasonField id="member-reason" value={reason} onChange={setReason} />
    </ActionDialog>
  )
}

/**
 * Replace the roles of an organization's member:
 * `PATCH /v1/admin/organizations/:organizationId/memberships/:membershipId`.
 * Opens from `?action=roles&membershipId=<id>&userId=<id>&value=<roles>`.
 */
export function MemberRolesAction({ search, target, onClose }: ActionProps) {
  const refresh = useAdminRefresh()
  const organizationId = target.organizationId ?? ''
  const membershipId = search.membershipId ?? ''
  const member = useQuery(adminUserQueryOptions(target.userId ?? ''))
  const [roles, setRoles] = useState(() => linkedRoles(search.value, []))
  const [reason, setReason] = useState(search.reason ?? '')

  const mutation = useMutation({
    mutationFn: () =>
      adminPreview.updateOrganizationMembership({
        organizationId,
        membershipId,
        roles: rolesInOrder(roles),
        reason: reason.trim(),
      }),
    onSuccess: async () => {
      toast.success('Roles updated')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Update roles"
      description="Replaces the member's roles. The organization keeps a confirmed owner, so taking the role from its last one is refused."
      confirmLabel="Update"
      pending={mutation.isPending}
      disabled={
        !organizationId || !membershipId || roles.size === 0 || !reason.trim()
      }
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'roles',
        value: rolesInOrder(roles).join(',') || undefined,
        reason,
      }}
    >
      <Subject label="Member">
        {member.data?.name ||
          member.data?.email ||
          target.userId ||
          membershipId ||
          '-'}
      </Subject>
      <RoleFields id="roles" roles={roles} onChange={setRoles} />
      <ReasonField id="roles-reason" value={reason} onChange={setReason} />
    </ActionDialog>
  )
}

function RoleFields({
  id,
  roles,
  onChange,
}: {
  id: string
  roles: Set<OrganizationRole>
  onChange: (roles: Set<OrganizationRole>) => void
}) {
  const toggle = (role: OrganizationRole, on: boolean) => {
    const next = new Set(roles)
    if (on) next.add(role)
    else next.delete(role)
    onChange(next)
  }

  return (
    <fieldset className="space-y-2">
      <legend className="mb-2 text-[13px] font-medium text-foreground">
        Roles
      </legend>
      {ORGANIZATION_ROLES.map((role) => (
        <label
          key={role.value}
          htmlFor={`${id}-${role.value}`}
          className="flex cursor-pointer items-start gap-3 rounded-lg border border-border px-3 py-2.5 hover:bg-accent/40"
        >
          <Checkbox
            id={`${id}-${role.value}`}
            checked={roles.has(role.value)}
            onCheckedChange={(checked) => toggle(role.value, checked === true)}
            className="mt-0.5"
          />
          <span className="min-w-0">
            <span className="block text-[13px] font-medium text-foreground">
              {role.label}
            </span>
            <span className="block text-[12px] text-muted-foreground">
              {role.description}
            </span>
          </span>
        </label>
      ))}
    </fieldset>
  )
}
