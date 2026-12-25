import { useQuery } from '@tanstack/react-query'
import { useAuth } from '@/components/global/auth/RequireAuth'
import { isConsoleImpersonationActive } from '@/lib/console-impersonation'
import { organizationsQueryOptions } from '@/lib/react-query/hooks/organizations'
import {
  findRoadmapFeedbackOrganizationId,
  isRoadmapFeedbackAccountAge,
} from '@/lib/console-banners/roadmap-feedback-audience'

export type RoadmapFeedbackAudience =
  | { status: 'pending' }
  | { status: 'hidden' }
  | { status: 'eligible'; organizationId: string }

/**
 * Who is asked about the 2027 roadmap: accounts that signed up at least 90
 * days ago and belong to an organization, on any plan. An operator
 * impersonating a customer is never asked, so nothing is filed in the
 * customer's name.
 *
 * Organizations are only fetched for accounts that pass the age check, and the
 * list is the one the console header already keeps in cache.
 */
export function useRoadmapFeedbackAudience(options: {
  enabled: boolean
  /** Organization open in the console, preferred over the others. */
  viewedOrganizationId?: string
}): RoadmapFeedbackAudience {
  const { account, isAuthenticated, isFetched } = useAuth()

  const candidate =
    options.enabled &&
    isAuthenticated &&
    isRoadmapFeedbackAccountAge(account?.registration) &&
    !isConsoleImpersonationActive(account)

  const organizations = useQuery({
    ...organizationsQueryOptions(),
    enabled: candidate,
  })

  if (!options.enabled) return { status: 'hidden' }
  if (!isFetched) return { status: 'pending' }
  if (!candidate) return { status: 'hidden' }
  if (organizations.isPending) return { status: 'pending' }

  const organizationId = findRoadmapFeedbackOrganizationId(
    organizations.data?.teams,
    options.viewedOrganizationId,
  )
  return organizationId
    ? { status: 'eligible', organizationId }
    : { status: 'hidden' }
}
