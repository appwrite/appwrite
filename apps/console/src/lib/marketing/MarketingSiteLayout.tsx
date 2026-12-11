import { lazy, Suspense, type ReactNode } from 'react'
import { useMatches, useRouterState } from '@tanstack/react-router'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { StandaloneCommandCenterScope } from '@/components/global/providers/StandaloneCommandCenterScope'
import { MarketingScrollToTop } from '@/lib/marketing/MarketingScrollToTop'
import { MarketingSiteLayoutProvider } from '@/lib/marketing/marketing-site-layout-context'
import { resolveMarketingRouteShellOptions } from '@/lib/marketing/marketing-route-shell'
import type { DocsMarketingSiteLayout as DocsMarketingSiteLayoutComponent } from '@/lib/marketing/DocsMarketingSiteLayout'

// Keep a direct module reference once preloaded before `hydrateRoot` (and in
// `/docs` `beforeLoad`) so initial hydration on `/docs*` renders synchronously
// without suspending while fast auth probes settle.
let loadedDocsMarketingSiteLayout:
  | typeof DocsMarketingSiteLayoutComponent
  | undefined
export function preloadDocsMarketingSiteLayout() {
  return import('@/lib/marketing/DocsMarketingSiteLayout').then(
    (m) => (loadedDocsMarketingSiteLayout = m.DocsMarketingSiteLayout),
  )
}
const DocsMarketingSiteLayoutLazy = lazy(() =>
  preloadDocsMarketingSiteLayout().then((DocsMarketingSiteLayout) => ({
    default: DocsMarketingSiteLayout,
  })),
)

const InitOrgPromoBannerLazy = lazy(() =>
  import(
    '@/components/pages/organizations/$orgId/overview/_components/InitOrgPromoBanner'
  ).then((m) => ({
    default: m.InitOrgPromoBanner,
  })),
)

type MarketingSiteLayoutProps = {
  children: ReactNode
}

function isDocsPath(pathname: string): boolean {
  return pathname === '/docs' || pathname.startsWith('/docs/')
}

function MarketingConsoleShell({ children }: MarketingSiteLayoutProps) {
  const matches = useMatches()
  const pathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })

  if (isDocsPath(pathname)) {
    if (loadedDocsMarketingSiteLayout) {
      const DocsLayout = loadedDocsMarketingSiteLayout
      return <DocsLayout>{children}</DocsLayout>
    }
    return (
      <Suspense fallback={null}>
        <DocsMarketingSiteLayoutLazy>{children}</DocsMarketingSiteLayoutLazy>
      </Suspense>
    )
  }

  const shellOptions =
    resolveMarketingRouteShellOptions(matches) ?? {
      showFooter: true,
      expandedFooter: true,
    }

  const headerBanner =
    shellOptions.headerBanner === 'init-org-promo' ? (
      <Suspense fallback={null}>
        <InitOrgPromoBannerLazy />
      </Suspense>
    ) : undefined

  return (
    <StandaloneCommandCenterScope context="account">
      <ConsoleLayout
        header={{
          marketingNav: true,
        }}
        headerBanner={headerBanner}
        showFooter={shellOptions.showFooter}
        footer={{
          expanded: shellOptions.expandedFooter,
        }}
      >
        <MarketingScrollToTop />
        {children}
      </ConsoleLayout>
    </StandaloneCommandCenterScope>
  )
}

export function MarketingSiteLayout({ children }: MarketingSiteLayoutProps) {
  return (
    <MarketingSiteLayoutProvider>
      <MarketingConsoleShell>{children}</MarketingConsoleShell>
    </MarketingSiteLayoutProvider>
  )
}
