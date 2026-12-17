import { useConsoleProfile } from '@/hooks/use-console-profile'
import { useOrganizationPlan } from '@/lib/react-query/hooks'
import { getPlanNameFromTier } from '@/lib/utils/plan-filter'

/**
 * Whether the console may offer an organization a sales conversation
 * (enterprise plans, 24/7 support, custom limits). Free organizations are never
 * pitched sales: their next step is the upgrade wizard. Consoles without billing
 * (self-hosted) always may. A Cloud organization may once its plan is known, so
 * the offer never flashes in front of a free organization while the plan loads.
 */
export function useContactSalesVisibility(
  orgId: string | null | undefined,
): boolean {
  const { features } = useConsoleProfile()
  const { plan } = useOrganizationPlan(orgId)

  if (!features.billing) return true
  return !!plan && getPlanNameFromTier(plan.$id) !== 'free'
}
