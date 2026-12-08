import { useQuery } from '@tanstack/react-query'
import type { Models } from '@appwrite.io/console'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  ADDON_KEY_PREMIUM_GEO_DB,
  ADDON_KEY_PREMIUM_GEO_DB_ORG,
  planSupportsAddon,
} from '@/lib/billing/addons'
import {
  organizationAddonsQueryOptions,
  projectAddonsQueryOptions,
  useOrganizationPlan,
  useProject,
} from '@/lib/react-query/hooks'
import {
  premiumGeoState,
  type AddonsRead,
  type PremiumGeoState,
} from '@/lib/usage/premium-geo'

function addonsRead(query: {
  data?: { addons?: Models.Addon[] }
  isError: boolean
}): AddonsRead {
  if (query.isError) return null
  return query.data ? (query.data.addons ?? []) : undefined
}

/**
 * Whether this project's usage may be broken down by the premium geo
 * attributes (see `premiumGeoState`). Off on self-hosted. Reads the add-on
 * lists only on plans that sell the add-on.
 */
export function useProjectPremiumGeo(
  projectId: string | null | undefined,
): PremiumGeoState {
  const { isSelfHosted } = useConsoleProfile()
  const cloudProjectId = isSelfHosted ? undefined : (projectId ?? undefined)
  const { project } = useProject(cloudProjectId)
  const teamId = project?.teamId
  const { plan } = useOrganizationPlan(teamId)

  const projectAddons = useQuery({
    ...projectAddonsQueryOptions(cloudProjectId),
    enabled:
      !!cloudProjectId && planSupportsAddon(plan, ADDON_KEY_PREMIUM_GEO_DB),
  })
  const organizationAddons = useQuery({
    ...organizationAddonsQueryOptions(teamId),
    enabled: !!teamId && planSupportsAddon(plan, ADDON_KEY_PREMIUM_GEO_DB_ORG),
  })

  if (isSelfHosted) return 'off'
  return premiumGeoState(
    plan,
    addonsRead(projectAddons),
    addonsRead(organizationAddons),
  )
}
