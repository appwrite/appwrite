import { markMarketingShell } from '@/styles/marketing-shell'
import { createFileRoute, Outlet, ScriptOnce } from '@tanstack/react-router'
import { NotFoundView } from '@/components/error/NotFound'
import { DocsPageShell } from '@/lib/docs/DocsPageShell'
import {
  MARKETING_PAGE_ROUTE_STATIC_DATA,
  marketingRouteLifetime,
} from '@/lib/marketing/route-static-data'
import { redirectIfMarketingDisabled } from '@/lib/marketing/marketing-route-guard'
import { preloadDocsMarketingSiteLayout } from '@/lib/marketing/MarketingSiteLayout'
import { SITE_TOOLS_SCRIPT } from '@/lib/webmcp/site/tools'
import { useSiteTools } from '@/lib/webmcp/site/use-site-tools'

export const Route = createFileRoute('/docs')({
  ...marketingRouteLifetime,
  beforeLoad: async ({ location }) => {
    redirectIfMarketingDisabled(location.pathname)
    await preloadDocsMarketingSiteLayout()
  },
  staticData: MARKETING_PAGE_ROUTE_STATIC_DATA,
  ssr: true,
  notFoundComponent: NotFoundView,
  component: DocsLayoutRoute,
})

function DocsLayoutRoute() {
  markMarketingShell()
  useSiteTools()
  return (
    <DocsPageShell>
      <ScriptOnce>{SITE_TOOLS_SCRIPT}</ScriptOnce>
      <Outlet />
    </DocsPageShell>
  )
}
