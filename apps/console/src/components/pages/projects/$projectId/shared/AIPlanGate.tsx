import type { ReactNode } from 'react'
import { useQuery, type QueryClient } from '@tanstack/react-query'
import { Button } from '@/components/ui/button'
import { UpgradeCurtain } from '@/components/ui/upgrade-curtain'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { SELF_HOSTED_PLAN_ID } from '@/lib/billing/addons'
import {
  organizationPlanQueryOptions,
  projectQueryOptions,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { LoadErrorCard } from '../ai/_components/LoadErrorCard'
import { planSupportsAI } from '../usage/usage-nav-config'

/**
 * Whether the project's plan has the AI service (`supportsAI`). The API
 * refuses it on any other plan, so the AI pages ask for nothing then. For
 * route loaders: they prefetch only on a yes. A failed lookup is not a yes
 * either, but the page tells it apart: `AIPlanGate` shows the error with a
 * retry, never the upgrade curtain.
 */
export async function loadProjectSupportsAI(
  queryClient: QueryClient,
  projectId: string,
): Promise<boolean> {
  const plan = await queryClient
    .ensureQueryData(projectQueryOptions(projectId))
    .then((project) =>
      queryClient.ensureQueryData(organizationPlanQueryOptions(project.teamId)),
    )
    .catch(() => null)
  return planSupportsAI(plan)
}

/** The same check for components. `isLoading` until the plan is known. */
export function useProjectSupportsAI(projectId: string | null | undefined) {
  const { project } = useProject(projectId ?? undefined)
  const { plan, isLoading } = useOrganizationPlan(project?.teamId)
  return {
    supportsAI: planSupportsAI(plan),
    isLoading: !project || isLoading,
    organizationId: project?.teamId ?? null,
  }
}

/**
 * Whether the plan could not be read, as opposed to a plan without AI. With
 * billing on, the plan query answers a failed request with the self-hosted
 * plan, which has no AI: there it stands for a plan that could not be read.
 */
export function isPlanLookupFailure(
  plan: { $id?: string } | null | undefined,
  error: unknown,
  billing: boolean,
): boolean {
  if (error && !plan) return true
  return billing && plan?.$id === SELF_HOSTED_PLAN_ID
}

/**
 * Upgrade curtain of the AI pages, over a preview of what the plan would show.
 * Rendered only when the plan lacks the service, or could not be read: then
 * it shows the error with a retry instead, as the plan may well have it.
 */
export function AIPlanGate({
  organizationId,
  children,
}: {
  organizationId?: string | null
  /** A static preview of the page, blurred behind the curtain. */
  children: ReactNode
}) {
  const t = useT()
  const { features } = useConsoleProfile()
  const planQuery = useQuery(organizationPlanQueryOptions(organizationId))

  if (isPlanLookupFailure(planQuery.data, planQuery.error, features.billing)) {
    return (
      <LoadErrorCard
        title={t('Failed to load your plan')}
        message={getErrorMessage(
          planQuery.error,
          t('Something went wrong. Please try again.'),
        )}
        actions={
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void planQuery.refetch()}
            disabled={planQuery.isFetching}
          >
            {t('Try again')}
          </Button>
        }
      />
    )
  }

  return (
    <UpgradeCurtain
      isLocked
      orgId={organizationId}
      analytics="ai-upgrade"
      title={t('AI is not part of your plan')}
      message={t(
        'Upgrade your plan to generate with AI models and bring your own providers.',
      )}
      className="overflow-hidden rounded-lg border border-border"
    >
      {children}
    </UpgradeCurtain>
  )
}
