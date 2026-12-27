import { useEffect } from 'react'
import { useQuery } from '@tanstack/react-query'
import { FULL_ACCESS, type ConsoleAccess } from '@/lib/console-roles'
import { isSSORequiredError } from '@/lib/sso-required'
import {
  organizationsQueryOptions,
  useOrganizationPlan,
  useOrganizationScopes,
} from '@/lib/react-query/hooks/organizations'
import { useProject } from '@/lib/react-query/hooks/projects'
import {
  consoleVariablesQueryOptions,
  isReviewsEnabled,
} from '@/lib/react-query/hooks/console-variables'
import { useActiveEnvironmentId } from '@/lib/active-environment'
import { consoleTeamQueryOptions } from '@/lib/react-query/hooks/teams'
import { useIsZeroAccount } from '@/hooks/use-zero-account'

export interface ConsoleHeaderDataSnapshot {
  project: ReturnType<typeof useProject>['project'] | undefined
  orgId: string | undefined
  backToOrganizationOrgId: string | undefined
  backOrganizationRefused: boolean
  access: ConsoleAccess
  zeroAccount: boolean
  organizationPlan: ReturnType<typeof useOrganizationPlan>['plan']
  isPlanFetched: boolean
  /** Code review runs in the project's region, and not in an environment. */
  reviewsEnabled: boolean
}

export const DEFAULT_CONSOLE_HEADER_DATA: ConsoleHeaderDataSnapshot = {
  project: null,
  orgId: undefined,
  backToOrganizationOrgId: undefined,
  backOrganizationRefused: false,
  access: FULL_ACCESS,
  zeroAccount: false,
  organizationPlan: undefined,
  isPlanFetched: false,
  reviewsEnabled: false,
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
  // Only a project has a region to ask, so organization pages skip the call
  const { data: regionReviewsEnabled = false } = useQuery({
    ...consoleVariablesQueryOptions(project?.region),
    enabled: !!project?.region,
    select: isReviewsEnabled,
  })
  // Reviews run on Git installations, which an environment cannot connect
  const environmentId = useActiveEnvironmentId(projectId)
  const reviewsEnabled = !!projectId && regionReviewsEnabled && !environmentId

  useEffect(() => {
    onSnapshot({
      project,
      orgId,
      backToOrganizationOrgId,
      backOrganizationRefused,
      access,
      zeroAccount,
      organizationPlan,
      isPlanFetched,
      reviewsEnabled,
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
    reviewsEnabled,
  ])

  return null
}
