import type { ReactNode } from 'react'
import type { QueryClient } from '@tanstack/react-query'
import { UpgradeCurtain } from '@/components/ui/upgrade-curtain'
import {
  organizationPlanQueryOptions,
  projectQueryOptions,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import { useT } from '@/lib/i18n/translate'
import { planSupportsAI } from '../usage/usage-nav-config'

/**
 * Whether the project's plan has the AI and Gateway services (`supportsAI`).
 * The API refuses both on any other plan, so their pages ask for nothing and
 * show the upgrade curtain instead. For route loaders.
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
 * Upgrade curtain of the AI and Gateway pages, over a preview of what the plan
 * would show. Rendered only when the plan lacks the services.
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
