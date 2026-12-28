import { useEffect } from 'react'
import { useMatches, useNavigate } from '@tanstack/react-router'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { getActiveProfile } from '@/lib/console-profiles'
import { isMarketingGatedRouteId } from '@/lib/marketing/marketing-route-guard'

/**
 * Client-side lock for marketing pages and docs when `marketing` is off.
 * Covers debug profile overrides, which SSR cannot see, so the route
 * `beforeLoad` guards pass on the server for the first document request.
 */
export function MarketingDisabledRedirect() {
  const matches = useMatches()
  const navigate = useNavigate()
  const { features } = useConsoleProfile()
  const onGatedRoute = matches.some((match) =>
    isMarketingGatedRouteId(match.routeId),
  )

  useEffect(() => {
    if (!onGatedRoute) return
    if (features.marketing || getActiveProfile().features.marketing) return
    void navigate({ to: '/', replace: true })
  }, [features.marketing, onGatedRoute, navigate])

  return null
}
