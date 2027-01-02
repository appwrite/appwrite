import {
  lazy,
  Suspense,
  useState,
  type ComponentType,
  type ReactNode,
} from 'react'
import { useMatches, useRouterState } from '@tanstack/react-router'
import { OptionalCatchBoundary } from '@/components/global/providers/OptionalCatchBoundary'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { StandaloneCommandCenterScope } from '@/components/global/providers/StandaloneCommandCenterScope'
import { MarketingScrollToTop } from '@/lib/marketing/MarketingScrollToTop'
import { MarketingSiteLayoutProvider } from '@/lib/marketing/marketing-site-layout-context'
import { resolveMarketingRouteShellOptions } from '@/lib/marketing/marketing-route-shell'
import type { DocsMarketingSiteLayout as DocsMarketingSiteLayoutComponent } from '@/lib/marketing/DocsMarketingSiteLayout'

// Keep a direct module reference once preloaded before `hydrateRoot` (and in
// `/docs` `beforeLoad`) so initial hydration on `/docs*` renders synchronously
// without suspending while fast auth probes settle.
// PascalCase because the React Compiler inlines `const DocsLayout = …` into the
// JSX tag: a lowercase name there renders as an unknown HTML element.
let LoadedDocsMarketingSiteLayout:
  | typeof DocsMarketingSiteLayoutComponent
  | undefined
export function preloadDocsMarketingSiteLayout() {
  return import('@/lib/marketing/DocsMarketingSiteLayout').then(
    (m) => (LoadedDocsMarketingSiteLayout = m.DocsMarketingSiteLayout),
  )
}
const DocsMarketingSiteLayoutLazy = lazy(() =>
  preloadDocsMarketingSiteLayout().then((DocsMarketingSiteLayout) => ({
    default: DocsMarketingSiteLayout,
  })),
)

// The Init banner sits above the header, so arriving late drops the whole page.
// Routes that show it await this in their loader; once loaded it renders
// straight away on client navigation instead of suspending to an empty slot.
let loadedInitOrgPromoBanner: ComponentType | undefined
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

function InitOrgPromoBannerSlot() {
  // Chosen once per mount: switching from the lazy wrapper to the loaded
  // module later would remount the banner and restart its animation.
  const [Banner] = useState(
    () => loadedInitOrgPromoBanner ?? InitOrgPromoBannerLazy,
  )
  return <Banner />
}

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
    if (LoadedDocsMarketingSiteLayout) {
      return (
        <LoadedDocsMarketingSiteLayout>
          {children}
        </LoadedDocsMarketingSiteLayout>
      )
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
      <OptionalCatchBoundary name="init-banner">
        <Suspense fallback={null}>
          <InitOrgPromoBannerSlot />
        </Suspense>
      </OptionalCatchBoundary>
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
