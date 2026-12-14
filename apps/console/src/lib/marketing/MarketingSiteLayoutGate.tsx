import type { ReactNode } from 'react'
import { useMatches, useRouterState } from '@tanstack/react-router'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { MarketingSiteLayout } from '@/lib/marketing/MarketingSiteLayout'
import { shouldUseMarketingSiteLayout } from '@/lib/marketing/marketing-route-shell'

type MarketingSiteLayoutGateProps = {
  children: ReactNode
}

/**
 * Persistent marketing chrome at the root outlet level.
 * Keeps ConsoleLayout/Header mounted across marketing route transitions
 * (same stability as /docs using DocsPageShell on a parent layout).
 *
 * Follows `resolvedLocation` (the route currently rendered in `<Outlet />`),
 * not the pending target: dropping the marketing layout on `pendingPathname`
 * strips the header off the still-mounted marketing page while Console/Auth
 * chunks and loaders are in flight.
 */
export function MarketingSiteLayoutGate({
  children,
}: MarketingSiteLayoutGateProps) {
  const resolvedPathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  const matches = useMatches()
  const { features } = useConsoleProfile()

  const useMarketingShell = shouldUseMarketingSiteLayout({
    marketingEnabled: features.marketing,
    pathname: resolvedPathname,
    matches,
  })

  if (!useMarketingShell) {
    return children
  }

  return <MarketingSiteLayout>{children}</MarketingSiteLayout>
}
