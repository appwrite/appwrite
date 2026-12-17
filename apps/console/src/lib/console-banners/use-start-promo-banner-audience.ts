import { useQuery } from '@tanstack/react-query'
import { useAuth } from '@/components/global/auth/RequireAuth'
import {
  useVisitorCountryCode,
  useVisitorCountryQueryState,
  useVisitorCountryResolutionComplete,
} from '@/hooks/use-visitor-country'
import { getConsoleAccountQueryRevision } from '@/lib/console-impersonation'
import { LONG_STALE_TIME } from '@/lib/react-query/hooks/constants'
import {
  isNonPayingConsoleCustomer,
  isStartPromoBannerCountry,
} from '@/lib/console-banners/start-promo-audience'

export type StartPromoBannerAudienceState =
  | { status: 'pending' }
  | { status: 'hidden' }
  | { status: 'eligible' }

/**
 * Start-eligible country + non-paying customers (signed-in) or eligible guests.
 * Waits for locale, account session, and (when signed in) organizations before resolving.
 */
export function useStartPromoBannerAudience(options?: {
  enabled?: boolean
}): StartPromoBannerAudienceState {
  const {
    isAuthenticated,
    isFetched: accountSettled,
    isPending: accountPending,
  } = useAuth()
  const countryCode = useVisitorCountryCode(options)
  const resolutionComplete = useVisitorCountryResolutionComplete(options)
  const localeQueries = useVisitorCountryQueryState(options)
  const inEligibleCountry = isStartPromoBannerCountry(countryCode)

  const orgQuery = useQuery({
    queryKey: ['organizations', 'console', getConsoleAccountQueryRevision()],
    queryFn: async () => {
      const { fetchOrganizations } = await import(
        '@/lib/react-query/hooks/organizations'
      )
      return fetchOrganizations()
    },
    staleTime: LONG_STALE_TIME,
    gcTime: LONG_STALE_TIME,
    retry: false,
    refetchOnMount: false,
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
    enabled: isAuthenticated && resolutionComplete && inEligibleCountry,
  })

  if (!resolutionComplete) {
    return { status: 'pending' }
  }

  if (localeQueries.localeFetching) {
    return { status: 'pending' }
  }

  if (!accountSettled || accountPending) {
    return { status: 'pending' }
  }

  if (!inEligibleCountry) {
    return { status: 'hidden' }
  }

  if (!isAuthenticated) {
    return { status: 'eligible' }
  }

  if (orgQuery.isLoading) {
    return { status: 'pending' }
  }

  const teams = orgQuery.data?.teams as
    | Array<{ billingPlan?: string; billingPlanId?: string }>
    | undefined

  return isNonPayingConsoleCustomer(teams)
    ? { status: 'eligible' }
    : { status: 'hidden' }
}
