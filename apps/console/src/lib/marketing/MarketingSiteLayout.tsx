import { lazy, Suspense, type ReactNode } from 'react'
import { useMatches, useRouterState } from '@tanstack/react-router'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { StandaloneCommandCenterScope } from '@/components/global/providers/StandaloneCommandCenterScope'
import { MarketingScrollToTop } from '@/lib/marketing/MarketingScrollToTop'
import { MarketingSiteLayoutProvider } from '@/lib/marketing/marketing-site-layout-context'
import { resolveMarketingRouteShellOptions } from '@/lib/marketing/marketing-route-shell'
import type { DocsMarketingSiteLayout as DocsMarketingSiteLayoutComponent } from '@/lib/marketing/DocsMarketingSiteLayout'
import type { InitOrgPromoBanner as InitOrgPromoBannerComponent } from '@/components/pages/organizations/$orgId/overview/_components/InitOrgPromoBanner'

// Keep direct module references once preloaded before `hydrateRoot` so initial
// hydration on `/docs*` and `/` renders synchronously inside `<Suspense>`
// without throwing a lazy promise while fast auth probes settle.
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

let loadedInitOrgPromoBanner: typeof InitOrgPromoBannerComponent | undefined
export function preloadInitOrgPromoBanner() {
  return import(
    '@/components/pages/organizations/$orgId/overview/_components/InitOrgPromoBanner'
  ).then((m) => (loadedInitOrgPromoBanner = m.InitOrgPromoBanner))
}
const InitOrgPromoBannerLazy = lazy(() =>
  preloadInitOrgPromoBanner().then((InitOrgPromoBanner) => ({
    default: InitOrgPromoBanner,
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

  const InitBanner = loadedInitOrgPromoBanner ?? InitOrgPromoBannerLazy
  const headerBanner =
    shellOptions.headerBanner === 'init-org-promo' ? (
      <Suspense fallback={null}>
        <InitBanner />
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
