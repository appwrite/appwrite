import { isRedirect, redirect } from '@tanstack/react-router'
import type { QueryClient } from '@tanstack/react-query'
import {
  getActiveEnvironmentId,
  restoreActiveEnvironment,
  setActiveEnvironment,
} from '@/lib/active-environment'
import {
  getActiveProfileFeatures,
  getActiveProfileId,
} from '@/lib/console-profiles'
import { hasActiveProjectBlock } from '@/lib/project-blocks'
import { projectEnvironmentId } from '@/lib/project-environments'
import {
  ensureProjectRegion,
  registerProjectRegionFromProject,
} from '@/lib/project-region'
import { consoleVariablesQueryOptions } from '@/lib/react-query/hooks/console-variables'
import {
  isProjectLockedByPlanUsage,
  isProjectLockedByProjectUsage,
} from '@/lib/billing/billing-limits'
import {
  isBudgetLimitReached,
  organizationQueryOptions,
  resolveProjectTeamIdFromConsole,
} from '@/lib/react-query/hooks/organizations'
import {
  productionProjectQueryOptions,
  projectQueryOptions,
} from '@/lib/react-query/hooks/projects'
import {
  getAppwriteErrorInfo,
  isHttpPaymentRequiredError,
  isHttpProjectAccessError,
} from '@/lib/utils/error-formatting'

export type ProjectLayoutRouteContext = {
  budgetLimitReached: boolean
  planUsageLimitReached: boolean
  projectBlocked: boolean
  budgetLimitTeamId: string | null
  paymentRequiredMessage: string | null
  paymentRequiredType: string | null
}

export const EMPTY_PROJECT_LAYOUT_CONTEXT: ProjectLayoutRouteContext = {
  budgetLimitReached: false,
  planUsageLimitReached: false,
  projectBlocked: false,
  budgetLimitTeamId: null,
  paymentRequiredMessage: null,
  paymentRequiredType: null,
}

export async function runProjectLayoutBeforeLoad({
  projectId,
  queryClient,
  pathname,
}: {
  projectId: string | undefined
  queryClient: QueryClient
  pathname: string
}): Promise<ProjectLayoutRouteContext> {
  if (!projectId) {
    return EMPTY_PROJECT_LAYOUT_CONTEXT
  }

  // Before anything is fetched: the environment the Console is in for this
  // project decides what every project request below and in the child loaders
  // acts on, and which cache it fills. Restored from session storage so a reload
  // and a fresh navigation both land in the same environment.
  restoreActiveEnvironment(projectId)

  // Region lookup may fail with 402 when budget-locked; ignore and continue.
  await ensureProjectRegion(queryClient, projectId).catch(() => {})

  const features = getActiveProfileFeatures()

  const redirectIfNested = () => {
    const pathParts = pathname.split('/').filter(Boolean)
    if (pathParts.length > 2) {
      throw redirect({
        to: '/projects/$projectId',
        params: { projectId },
        replace: true,
      })
    }
  }

  // Always resolve the project first. Throwing on access errors stops the
  // rest of the match (child beforeLoad + loaders) so nested pages cannot
  // re-fetch project.get and hang the fullscreen loader.
  const ensureProject = () =>
    queryClient.ensureQueryData(projectQueryOptions(projectId))
  let projectData: Awaited<ReturnType<typeof ensureProject>>
  try {
    // The restored environment may have been deleted while this tab was
    // elsewhere, which fails the fetch with the header set. Leave it, which
    // drops the failed query, and load the project itself rather than carry a
    // dead environment on every request. Other errors are handled below.
    projectData = await ensureProject().catch((projectError: unknown) => {
      if (
        !getActiveEnvironmentId(projectId) ||
        getAppwriteErrorInfo(projectError).type !==
          'project_environment_not_found'
      ) {
        throw projectError
      }
      setActiveEnvironment(projectId, null)
      return ensureProject()
    })
    registerProjectRegionFromProject(projectData)

    // Inside an environment the project answers as the environment. The header
    // names the project it belongs to before it, so that is resolved before
    // the layout renders rather than popping in beside the environment's name.
    if (projectEnvironmentId(projectData)) {
      await queryClient
        .ensureQueryData(productionProjectQueryOptions(projectId))
        .catch(() => {})
    }

    // Self-hosted usage availability is a backend capability. Resolve the
    // public Console variable before child route guards and navigation render.
    if (getActiveProfileId() === 'self-hosted') {
      await queryClient
        .ensureQueryData(consoleVariablesQueryOptions(projectData?.region))
        .catch(() => {})
    }
  } catch (error) {
    if (isRedirect(error)) throw error

    // Budget cap and unpaid invoices both block project-scoped APIs with HTTP 402.
    // Resolve teamId via the console projects API so we can still show the lock curtain.
    if (isHttpPaymentRequiredError(error)) {
      if (features.billing) {
        const teamId = await resolveProjectTeamIdFromConsole(projectId)
        const paymentRequired = getAppwriteErrorInfo(error)
        redirectIfNested()
        return {
          budgetLimitReached: true,
          planUsageLimitReached: false,
          projectBlocked: false,
          budgetLimitTeamId: teamId,
          paymentRequiredMessage: paymentRequired.message,
          paymentRequiredType: paymentRequired.type,
        }
      }
      console.warn('Failed to resolve budget limit in beforeLoad:', error)
      return EMPTY_PROJECT_LAYOUT_CONTEXT
    }

    // 401/403/404: stop child beforeLoad/loaders so they cannot re-fetch and hang.
    if (isHttpProjectAccessError(error)) {
      throw error
    }

    console.warn('Failed to resolve project in beforeLoad:', error)
    return EMPTY_PROJECT_LAYOUT_CONTEXT
  }

  const projectBlocked = hasActiveProjectBlock(projectData, projectId)
  if (projectBlocked) {
    redirectIfNested()
    return {
      ...EMPTY_PROJECT_LAYOUT_CONTEXT,
      budgetLimitTeamId: projectData?.teamId ?? null,
      projectBlocked: true,
    }
  }

  if (!features.billing) {
    return EMPTY_PROJECT_LAYOUT_CONTEXT
  }

  const teamId = projectData?.teamId
  if (!teamId) {
    return EMPTY_PROJECT_LAYOUT_CONTEXT
  }

  try {
    // beforeLoad runs on every navigation inside the project, so a cached
    // organization answers at once and refreshes in the background once it
    // is 30 seconds old; only a cold cache waits on the request.
    const organization = await queryClient
      .ensureQueryData({
        ...organizationQueryOptions(teamId),
        staleTime: 30 * 1000,
        revalidateIfStale: true,
      })
      .catch(() => null)

    const budgetLimitReached =
      isBudgetLimitReached(projectData) || isBudgetLimitReached(organization)
    // Curtain only for cycle-consumed metrics. Storage/users overage must
    // leave the project open so customers can delete resources.
    const planUsageLimitReached =
      !budgetLimitReached &&
      (isProjectLockedByProjectUsage(projectData) ||
        isProjectLockedByPlanUsage(organization))

    if (budgetLimitReached || planUsageLimitReached) {
      redirectIfNested()
    }

    return {
      budgetLimitReached,
      planUsageLimitReached,
      projectBlocked: false,
      budgetLimitTeamId: teamId,
      paymentRequiredMessage: null,
      paymentRequiredType: null,
    }
  } catch (error) {
    if (isRedirect(error)) throw error
    console.warn('Failed to resolve budget limit in beforeLoad:', error)
    return EMPTY_PROJECT_LAYOUT_CONTEXT
  }
}
