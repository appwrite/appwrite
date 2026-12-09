import { useEffect } from 'react'
import { useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { FULL_ACCESS, type ConsoleAccess } from '@/lib/console-roles'
import { isSSORequiredError } from '@/lib/sso-required'
import {
  organizationsQueryOptions,
  useOrganizationPlan,
  useOrganizationScopes,
} from '@/lib/react-query/hooks/organizations'
import { useProject } from '@/lib/react-query/hooks/projects'
import { consoleTeamQueryOptions } from '@/lib/react-query/hooks/teams'
import { useIsZeroAccount } from '@/hooks/use-zero-account'

export interface ConsoleHeaderDataSnapshot {
  project: Models.Project | undefined
  orgId: string | undefined
  backToOrganizationOrgId: string | undefined
  backOrganizationRefused: boolean
  access: ConsoleAccess
  zeroAccount: boolean
  organizationPlan: ReturnType<typeof useOrganizationPlan>['plan']
  isPlanFetched: boolean
}

export const DEFAULT_CONSOLE_HEADER_DATA: ConsoleHeaderDataSnapshot = {
  project: undefined,
  orgId: undefined,
  backToOrganizationOrgId: undefined,
  backOrganizationRefused: false,
  access: FULL_ACCESS,
  zeroAccount: false,
  organizationPlan: undefined,
  isPlanFetched: false,
}

type ConsoleHeaderDataProps = {
  projectId: string | undefined
  orgIdFromRoute: string | undefined
  preferredOrgId: string | undefined
  shouldValidateBackOrganizationLink: boolean
  onSnapshot: (snapshot: ConsoleHeaderDataSnapshot) => void
}

/**
 * Lazy-mounted Console data bridge for `ConsoleHeader`. Runs project,
 * organization, RBAC scope, and billing plan queries only when the user is
 * signed in or viewing a project route, keeping Console hooks and the SDK out
 * of guest marketing/blog/docs bundles.
 */
export function ConsoleHeaderData({
  projectId,
  orgIdFromRoute,
  preferredOrgId,
  shouldValidateBackOrganizationLink,
  onSnapshot,
}: ConsoleHeaderDataProps) {
  const { project } = useProject(projectId)
  const orgId = projectId
    ? (project?.teamId ?? undefined)
    : (orgIdFromRoute ?? preferredOrgId)

  const { data: consoleOrganizations, isSuccess: consoleOrganizationsLoaded } =
    useQuery({
      ...organizationsQueryOptions(),
      enabled: shouldValidateBackOrganizationLink && !!orgId,
      staleTime: 0,
      refetchOnMount: 'always',
      refetchOnWindowFocus: true,
    })

  const backToOrganizationOrgId = shouldValidateBackOrganizationLink
    ? consoleOrganizationsLoaded &&
      consoleOrganizations?.teams?.some((team) => team.$id === orgId)
      ? orgId
      : undefined
    : orgId

  const { error: backOrganizationError } = useQuery({
    ...consoleTeamQueryOptions(orgId),
    enabled: shouldValidateBackOrganizationLink && !!orgId,
  })
  const backOrganizationRefused = isSSORequiredError(backOrganizationError)

  const { access } = useOrganizationScopes(orgId ?? project?.teamId)
  const zeroAccount = useIsZeroAccount()
  const { plan: organizationPlan, isFetched: isPlanFetched } =
    useOrganizationPlan(orgId)

  useEffect(() => {
    onSnapshot({
      project: project ?? undefined,
      orgId,
      backToOrganizationOrgId,
      backOrganizationRefused,
      access,
      zeroAccount,
      organizationPlan,
      isPlanFetched,
    })
  }, [
    onSnapshot,
    project,
    orgId,
    backToOrganizationOrgId,
    backOrganizationRefused,
    access,
    zeroAccount,
    organizationPlan,
    isPlanFetched,
  ])

  return null
}
